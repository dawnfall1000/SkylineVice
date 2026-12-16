# PS5 retail temporal reconstruction and ReScaleFrame

## City173 source rectangles

At epoch 1248 the color, depth and water motion observations matched the
PO-13 images on the same command buffer. The motion match was absent at
1366. At 2396 color and depth used a 2560×1312 scissor at y=64. The
water motion write used 2560×1440 at y=0. Retain the model write separately
when later draws target the same images. These observations establish
recording only. They leave the motion convention, full-frame validity,
history, resolve dispatch and GPU completion open.

## Scene mask storage and dispatch

CS289 in the main mounted FXDB has code hash 980fbba1abacdbcb. At offsets
004 and 00C the shader combines the group index in s4/s5 with the local
lane to address the source. At B58 it selects a zero or one. B60 and B64
restore the group index as the store coordinates and B68 loads the image
descriptor at USER[2]+50. B74 writes one mask texel per group. The
destination extent therefore equals the dispatched group counts.
036A16BC and 036A16BF halve the selected source mip dimensions before
rounding each up to groups of eight. For 2560 by 1440 the result is 160
by 90. The reciprocals still use the full source mip.

The shared depth recorder selects the mounted classification variation
14 and lowers binding 17 with the R8_UINT companion's numeric type. The
mounted regression checks for a single unsigned writable 2D image and
six push dwords. The recorded operation retains both native input images
and the scene target batch through the compute dependency. Missing sampled
contents omit the operation before writable transitions. Command and
tracker failures propagate. CS2705 still requires a tracked input.

The 128-byte publication at 036A159A uses the same camera depth coefficients
as CS280. Its words 4 and 5 divide the scalar at 09C7B1B0 by the two
published values at 0D79C06C. The source is the keyed water mip at BF63DB8.
Job 82 continues to select variation 5 with its own halved grid.

City90 reached range 70 at epoch 1318. The recorder rejected its initial
320 by 180 grid before dispatch. It also reported two unowned constant
records and an absent sampled slot. The corrected bindings are as follows.

| Shader read | Engine publication | Validation |
|---|---|---|
| F12, USER[0] pointer 1280 | B78C557C, block BE3CE20 | Check BE4542E and the exact address, snapshot B20 bytes including offset AB8 |
| F14, USER[0] pointer 1298 | ADEDFF3F, rotating BF69608 | Check BF69600 and the worker-selected row before snapshotting 48 bytes. Shader 43C reads the first 32 |
| B395, USER[0]+FE0 | 15488D3D, water raster index | For the active water path, follow BF63D98 to the keyed backing and its sampled record at +28. Resolve the real R16_UINT view |
| B12, USER[0]+D00 | 0F0A6594, inherited image | Use the resolved R16_UINT view for integer loads at 08C and 098 |

These corrections have mounted and CPU test evidence. City90 did not run
the corrected dispatch. The device was lost in frame 438 with only one
tree-caster completion marker reached.

## Bloom dependency of local exposure

The PO-14 caller at 03846309 places BF0F168 in the bloom request at +20.
Row 80 calls 0629EFB0 with ESI=1 and returns after the first level at
0629F203. Row 86 updates +90 from the BF03750 backing and calls the same
owner at 03847848 with ESI=0. Only this call continues through the chain.
If +50 and +58 are both present, level 1 uses compute. If +60 is also
present, level 2 goes from +18 to +60 at 0629F32E. Otherwise the graphics
path at 0629F45D uses +18 and +20. The next level reads +20 on both paths.
At 03FD04A3 the companion constructor takes the backing from the +20
wrapper and publishes BF0F1A8 at 03FD04AF. Verify both generations at
record time before crediting a compute write. The startup Bloom declaration selects
the mounted stages but has no live PO-14 recorder yet.

`native_post/bloom_route.rs` plans the two rows from the selected source W,
eight sampled wrappers and eight optional companion views. The first
variation is 0 for row 80 and 3 for row 86 (0629EFD6..0629EFEC).
Compute level 1 selects variation 2. Subsequent compute levels and the
graphics suffix use 0. Once a companion is absent the remaining levels
stay on graphics. The planner tests every transition and checks sampled
sources even on the compute path. The recorder still needs the constants,
the intervening state updates after 0629F023 and the view lifetime checks.

City91 recorded CS289 and CS2705/2706 at epoch 1302. MV-13 could not
sample BE85BE8 for CS2707. MV-14 reported missing CS2708, null view
records for B14, B479 and B10, and unresolved B11. The later MV-16
shadow reveal was omitted. Its clear alone cannot establish the required
shadow result. PO-17 still reported no full post write at row 100.

## Classifier and reveal inputs after City95

The [empty-upload branch](../../tools/ida/batches/planezero/README.md)
clears the selected slot. CS123 and the PPPC reveal variants share a
single plane publication. On an empty upload the descriptor writer requires
enabled Vulkan null descriptors, a single read-only storage buffer or
float uniform texel buffer, and USER2+10 or USER4+30. It allocates no
plane bytes. A zero semantic word skips the original helper and cannot
establish that clear.

The City95 selector was 11. The native preflight now verifies the mounted
technique, variation, stage, header and code identities and lowers the
scene 13 adapter for each CS137 through CS154 variation. Only consumed
paths enter the link check. Static samplers and the adapter's direct input
have separate owners. Missing links remain errors. The mounted test
`mounted_reveal_paths_for_all_variations` reported 32 to 46 paths per
variation including the direct input. Cache entries retain a weak reference
to the mounted database. A new publication forces reflection again.

The reveal reads geometry semantic 598EAD6B from row 9 with a 32-byte
stride and the current frame lease. Water semantics 11C755B3, 1C190CD1,
47EC835D and 9E8579C5 use the worker parity and enabled byte of 016523F0.
The inactive branch selects the opaque black texture. Mounted views keep
their issued token and native views still need tracked contents.

The row 88 feedback plan simulates the write stamp before the read cursor
selection of 0133CA50. Its proposed root and view are diagnostic. Only a
completed CS130 write can supply a GPU sample. The preflight can check
sibling shader inputs once while this dependency is missing. It cannot
publish a classification or record a partial sequence.

## City95 tiled lighting inputs

The first row 234 report contains 143 incoming-binding lines for 145 draws.
Compare two complete reports with
`py -3.12 -B tools/census/tile_binding_delta.py target/ps5-kyty-city94.log.err target/ps5-kyty-city95.log.err`.
The comparison expands grouped draws and checks the resolved list for every
previous omission. City95 reduced missing occurrences from 3,805 to 3,149
and distinct missing slots from 50 to 39. The same draws resolved A163,
A490, B12, B168, B205, B207, B395, B464, B466, B488 and F10 with no new
omissions. No draw reached recording. Another 35 draws failed before the
incoming binding check.

The tiled pixel programs declare unsigned inputs at USER2 offsets D0,
290, D00 and FE0. A populated record keeps its selected view and tries
the mounted dictionary only if the ordinary reader has no binding. Null
B488 and F10 use the inherited C5967399 and DA94F6AF publications. B395
uses the active water index for 15488D3D. The inactive default remains
unresolved. B201, B428, B493 and B494 still carry view records with no
token at +18. An absent token does not establish a default texture.
CS289 recorded, but shadow reveal still lacked classifier output. None of
these binding checks establishes post colour availability for RSF.

## Shadow input before tiled lighting

The MainView list numbers calls by address. Row 275 is an out-of-line
alternative to row 147. On the enabled branch at 036ABBAD, a null
classifier or an owner with +108 different from 1 selects 036ABC5A.
Otherwise 036ABC2E and 036ABC55 transfer to the profiling block at
036BA937 or 036BA93F. Bit 2 at 036BA9AB selects 036BABDB, which calls
0643D350 and jumps to 036BAF96. Both profiling exits rejoin 036ABC5F.
The [verified sites](../engine/boundary-coverage/live-anykyty/shadowjoin-names.tsv)
place the reveal in range 71 before the auxiliary mask and tiled draws.
The original inventory retains its row numbers. The live scheduler
groups both alternatives under MV-09 and skips the late duplicate.

The storage view BE85BF0 and sampled view BE85BE8 must identify the
same native image, backing and subresources. At 00931D6B the wrapper's
+8 backing is passed to 0092A310. That function takes the sampled
record at +28. The recorder retains the sampled view at the producer
and rechecks placement for consumers in ranges 78 and 80. The async
route requires a current reveal write. CS121 initialized D21DC24E in
City91, but that alone does not satisfy this dependency.

The pixel binder reuses B10, B14, B11, B479 and B487 through the indexed frame
owners, F12 through the CPU block at BE3CE20 and F14 through the
current worker's BF69608 rotation. It checks the linked offsets,
semantic classes and pending publications. For structured inline
geometry it compares the live owner address, size and stride against
the published window before sharing the draw snapshot. A matching
slot number alone cannot select a stale allocation.

The [indexed frame texture branch](../../tools/ida/batches/frameindex/README.md)
uses wrapper indices 0, 1, 2, 3 and 5 in that order. City93 incorrectly
associated B487 with the index 3 hash. The semantic check rejected it.
City94 selects B487 through word 4 and wrapper 5.

For comparison, stop at the first MV-14 row 234 group summary in each
stderr log. Match the 143 distinct draw-group labels reporting incoming
binding errors (145 draws), then compare the slots before and after the
resolved marker. All three captures had the same labels.

| Boot | Distinct missing slots | Previously missing slots now listed as resolved |
|---|---:|---|
| City91 | 64 | Baseline |
| City93 | 53 | A30, A142, A144, A145, A146, A285, B10, B11, F12, F14, F75 |
| City94 | 50 | B14 and B479 in 143 groups each, B487 in 114 |

Each of these 14 slots appears in the resolved list of every matching
group that previously lacked it. All three first summaries still report
zero recorded draws out of 180. City94's range 71 reveal lacked a
classifier result, so CS2707 and CS2708 did not run.

### Directional visibility feedback

The mounted main FXDB CS130 hash is df1237b913100fbe. Its load at +5C
fetches eight dwords from USER2. The upper four select the 11654DA0
output at USER2+10 for the formatted single-component store at +1D4.
The engine dispatches one group. Row 88 reads a float from an earlier
lane of the dynamic buffer through 0133CA50, before this frame's
classification. The read and write belong to different points in time.

`classifier_feedback.rs` models 0643AA66..AA92 and 0643ABFA..AC33 for
the serial and lane, then 0643AB48..ABDB for the mode and visibility bit.
The selected sample is compared with the indexed threshold at aux+1B4
and with 0.25. A failed engine lock follows 0643AB8E. Missing native
storage is a distinct condition and cannot be passed as a failed lock.
The live path still needs the owner+0xB0 buffer views, GPU completion
before the CPU read, the handle predicate and the real stores.

## City89 producer dependencies

At epoch 1219 the material descriptor sets passed validation. The first
uninitialized read was the scene 26 tail mask, a 160 by 90 R8_UINT image
at 0xff2e9654d0. MV-14 could issue none of the 145 eligible draws. The 35
unverified readers remain separate. PO-17 passed the opaque black lookup.
Its draw lacked a full write to VIEW_F168 (320 by 180 B10G11R11, generation
1). The grid also reported missing sources E8676FC2, 978FD5DD and 8C7DCC95.
The initial allocation clear cannot establish any of these producers.

The original main-view branch at 036A13C5 requires byte BF5F4DC equal to 1
and BF5F4DE bit 0 set. The consumer's shared-bit test alone cannot prove
the writer ran. The producer uses BF63DB8 at 036A141A and publishes a
128-byte constant range at 036A159A. It reads BF1A470 at 036A15D2 and
the selected view through r15 at 036A1676. BF1A4E8 is the writable
companion of BF1A4E0 (04239E1B and 04239E73). At 036A16B5..1745 the
companion enters the D table through B3EFAC2. The root B3EFA88 and
selector B3EFA91 select ComputeClassificationTechnique variation 14
(+0x150, pass 23, CS289). Row 53 dispatches at 036A18BF with rounded
8 by 8 groups and z=1. Verify the store type for D semantic 54C16767
at USER[2]+0x50 before enabling this dispatch. The existing reflection
reports Float and the target needs Uint. Preserve the access bookkeeping
at 036A16FD and after 036A190E. No write receipt exists yet.

At epoch 1221 the camera matrices had an exactly transposed rotation.
The translated row of the forward product exceeded 0.001 while the
reverse product remained within tolerance. The camera check now bounds
the extra error per axis by the measured rotation residual times the
absolute position. This only applies to affine transposed pairs. The
projection inverse and reverse translation checks retain the original limit.

## City88 world frames

The staged run reached epoch 1818 with the wind-tree caster skip. The window
still showed loading art in the 205-second capture. At epoch 1338 scene 26
resolved. CS2705 alone failed its material inputs. Its C557 storage view
at USER[2]+0x50 uses the keyed list published at 06301225 and aliased by
0630124D. The allocation already requested both Vulkan texel usages. The
keyed root adapter now registers those capabilities against the allocation's
weak lease. Verify both dispatches and the dependent MV-14 masks together.
The missing mask prevented 145 eligible lighting draws in the first frame.

The PO-17 default at 0E769EF0 held backing 0x1001a2ae00. Looking that value
up as a sampled record failed. The job now follows the backing's +0x28
publication and checks its generation. PO-18 needs the resulting A and D
publications in the same frame. Neither draw was proven in City88.

PO-13 reported 2560 by 1440 colour, depth and motion for 3840 by 2160
output. Camera index 1 bank 1 passed with vertical FOV 0.83644855 radians
and zero projection jitter. Index 0 bank 0 failed the view and basis inverse
check. Capture both matrices on rejection before changing the tolerance.
No RSF provider dispatch or history reuse was demonstrated.

## Material dispatch and exposure after City38

The normal MV-08 row now prepares both material stages after the 120-command reset.
It resolves the selected mounted technique and both pass links before recording.
CS2705 requires the earlier CS518 reset in the same frame and checks both diffuse
allocation generations. The three scalar stride fields belong to A501, C557 and
A170, as verified by lowering the local mounted programs. The grid reader and list
writer use typed texel views. The 1,025-element R16G16_UINT table reuses its row
180 view after checking the allocation lease. The static sampler comes from the
pipeline. Missing inputs omit the pair and leave the reset unclaimed.

The direct dispatch uses the actual tile dimensions. A private R32 float view
receives the original D32 depth bits, including pixels that CS2705 will leave
alone. Only depth is copied back. CS2706 reads the two masks from those same
images and mip levels with an 8 by 8 reduction. Its output dependency covers
shader reads and indirect command reads. MV-14 checks recording identity and the
argument lease. That check does not draw the lights or attest GPU completion.

With SKYLINEVICE_DUMP set to the local package, run the focused tests from the
repository root. These tests read the mounted shaders without starting the title.

```text
cargo test --release -p skylinevice-arena-host --lib -- --include-ignored --test-threads=1 native_mainview::tile native_mainview::water_row_resources native_lighting::weathering_inputs native_lighting::cascade_classify_live native_post::blur_taps native_post::exposure_pair native_post::rec_blur native_post::tests::blur
```

Local target/city43-gpu.log records 84 passes. The CS2706 test checks the actual
mounted program on a physical GPU with a 17 by 10 logical source, poisoned
padding, six reduced mask pairs and all 480 indirect dwords. Classification
itself has mounted reflection coverage and separate transfer tests. Its live
reads and outputs are still unverified.

### Tiled lighting before exposure

MV-14 row 234 selects 180 draws from 240 recipes. The two variants share
one 16-byte command per group and tile. A command at BF6DFB0 is valid for
the current frame only after MV-08 recorded the reduction for that allocation.
The vertex inputs at USER6 and USER7 are the command index and the one-based
variant. The graphics binder keeps those words separate from buffer strides.

The [F11 stores](../engine/boundary-coverage/live-anykyty/tilevertex-names.tsv)
use the selected colour mip and both mask extents. VS6348 reads a private
64-byte projection. The multiplier is an integer even though the engine moves
its bits with VMOVSS. The receipt preserves the source multiplier. In the
native indirect buffer and the private upload, both modes use six vertices.
VS6348 (FNV-1a 1af98648138fbbd0) divides by that multiplier at 00DC..0110.
At 0220..0274 the corner IDs become 0,1,2 then 1,2,3. Opposite windings
require culling to be off. The packet builder resolves the retained
recipe's blend, raster and depth IDs, including the optional integer target.
Effective depth writes and nontrivial stencil operations would conflict with
the read-only attachment and still prevent this packet from being built.

The [PS6175 stores](../engine/boundary-coverage/live-anykyty/tilepixel-names.tsv)
extend the pair's private projection to 0x218 bytes. MV-08 captures the
values while the producer's guest TLS is available. The read at 4688 consumes
two unsigned dimensions at +210 and +214 before the image load at 46B8.
The address loaded into s92 at 1E40 survives through the +50 reads at
2574 and 271C. Using only the first indirect read would miss that width.

| F11 offsets | PS6175 PCs | Origin |
|---|---|---|
| 30, 40..50 | 0A9C, 4654, 2574, 271C | Conditional TLS bank bit, four-word vector and selected B9AAC10 mip width |
| 88 | 1E78 | Mode sum and flags, including the auxiliary child at 036C049A |
| B0..BC, D0..D8 | 48D4, 48C0, 48E4 | Curve vector, scale, bias and reciprocal, with interpolation at 036BF56F |
| 1D8..1DC | 0FD4 | Scaled pair or zero via 036BF4F9 or 036BF517 |
| 1E4..1EC, 210..214 | 1224, 0A3C, 4848, 4688 | Raw globals, pixel mode and texture dimensions |

The indirect receipt carries the grid, multiplier and a distinct snapshot per
reset. A projection error stays local to the pixel consumer. Both stage
relocations use one upload. Reusing the same indirect buffer or vertex count
cannot establish that the original grid or snapshot survived a second reset.

The command owner retains the two CS2706 storage views. At range 80 the
vertex reader matches B9AABB8 and B9AABE0 to those exact images and selected
subresources through their primary wrappers. It joins the B9AAA4C and
B9AAA50 publications by semantic ID, so a change in descriptor order cannot
swap the two masks. B9AAA4E selects a separate floating-point mask from MV-13.

The mounted test links VS6348 with each pixel variant. The two vertex masks
are unsigned, as required by the bitwise consumers at 17C and 198. The
fragment program needs two independently indexed texture arrays at USER0+10h,
one for 2D and one for cube views. The linker resolves four descriptor slots
including the count buffers. The capacity-specific layout resolves those
four claims after sampled views have been acquired.
The first-frame audit checks the recipe selection, scene constants and
indirect offsets. It does not record lighting commands or publish lit colour.

The mounted shader census gained 25 pairs in City58. Three examples explain
why the original refusals were too broad. Offsets below are shader PCs.

| Pixel shader | Producer and consumer | Verification |
|---|---|---|
| 6185 | The SCC branch at 2A20 can skip the replacement of v8. The multiply at 2A6C feeds the first-lane read at 2A84. | Check both definitions of v8 and the other multiply operand independently. |
| 6186 | The two-word load at 05DC writes v38 and v39. Slot 29 of v40 remains live at 2998. The same bank saves the low word of the USER2+A0h descriptor at 2EA8 and restores it at 5120 for the next iteration. | Shifting the load one register into the bank must invalidate the spill. |
| 6192 | Three lane-local DS reads at 42B0 through 42C0 write v0, v3 and v1. The scalar conversion in v2 at 42AC still feeds the multiply at 42DC. | A destination of v2 invalidates that proof. A later quad exchange at 4604 still prevents linking this pair. |

### Auxiliary tile mask

[Row 212](../engine/boundary-coverage/live-anykyty/tileaux-names.tsv) in range 78
records CS2707 and CS2708. The branch at 036B3F12 only skips packed scene
bookkeeping. Both arms reach the same compute calls. The B9AAAF2 selector
chooses variations 4 and 5. Their FNV-1a hashes are 1c082afa7d97659b
and efe6e59a85838159 respectively.

CS2707 reads projection bytes 4C..53, the captured F11 cascade bit and two
gathers. The gathers use scene13 (0CDE1598) and the sampled cascade result
(754943FC). Both require write receipts for the active frame. The first
dispatch writes R8_UNORM through B9AABF8. CS2708 samples the same image
through B9AABF0 and writes B9AAC08. Each 8×8 group clamps coordinates to
F11+18/+1C, converts normalized red to uint and reduces by maximum. In the
physical GPU test only texels equal to 255 set a cell, including ragged edges.

The range-80 reader matches B9AAC00 to the retained reduced writer before
binding the third VS6348 image. A failed input check leaves the row unowned
and no receipt is published. Offscreen reduction does not prove that the
full dispatch or vertex consumer ran during title startup.

### Sorted light inputs for PS6175

The [City87 pair census](../../crates/sv-shader/evidence/tiled-lighting/city87.tsv)
records all 240 mounted recipes. The hashes identify the two linked SPIR-V
modules before descriptor relocation, obtained with default lowering options
and unsigned vertex masks. The pixel linker now treats USER2 offsets
40h and C0h as unsigned texels and 3A0h and 4C0h as unsigned image reads.
PS6175 consumes the first texel as packed bits at 0B04..0B18. The 115
pixel hashes from City66 changed with the City72 input correction and
again with the City73 output correction. All 199 pairs passed Vulkan 1.3
spirv-val. The remaining rows identify the first refused shader PC. They
split into 19 unproven uniform values, 14 possibly live reduction
temporaries and eight unbounded code-table loads. Later failures can still be hidden by these.

City79 adds PS6196, PS6225, PS6226, PS6285 and PS6346. PS6225 moves
s0 into v7 at 1A1C before the scalar compare. Its branch at 1A24 skips
to 1C4C. PS6196 initializes v0 to zero at 35BC for the skip to 3778.
On the other path the first split rejoins at the s0 reload at 36F0
before restoring EXEC. The full copy at 3724 and subset copy at 3758
use the same s107. The scratch value at 370C cannot reach the read at 3788.
PS6135 and PS6165 reached the quad exchange refusal in City79.

Quad operations inside uniform loops need the same dynamic iteration
for every participant. The planner tests the exit and back edge as well
as the enclosing arms. In PS6183 the outer EXECZ at 37E4 encloses both
loops at 3AA4 and 3B6C. City82 proves the participants share the
reduced bounds and bitset on entry and every back edge. At the SCC exit
each quad continues if any participant needs the next iteration. Excluded
lanes supply values at 3ED0 and keep their original write predicates.

At 1094..10D4 the compiler takes the parity of two floored coordinates,
forms a two-bit index and triples it. The three relative reads can only
reach v0 through v11. This preserves the descriptor saved in v37 lane 14
at 3D4C and restored at 5B6C. PS6301 uses v33 lane 23 for two purposes.
The mask store at 3890 affects only its branch. The other branch reloads
the number from 2BCC at 46FC.

Relative to [City60](../../crates/sv-shader/evidence/tiled-lighting/city60.tsv),
the restored EXEC split now admits PS6195 and PS6255. Wave32 compares write
one mask word. In PS6119 the compare at 0560 preserves s107 for the OR at
0574 and the select at 0580. City86 links 54 global-glint variants.

City86 tracks which lanes can still contain a reduction result on each
control-flow path. PS6134 saves s16 in v40 lane 1 at 4A80 and s1 in lane 0
at 4A9C. The reloads at 4B2C and 8398 only read the new values. A path
around either store invalidates that conclusion. In PS6127 the select
at 4568 reads the Wave32 mask s17. This leaves s18 available for 4570.

PS6173 uses v48 for a quad exchange at 0B30 before any spill. The first
spill at 17F8 ends that freedom. The later multiply at 6038 must cover
every lane that accumulates into v48 at 6F78. PS6313 selects between
the zero at 33F4 and the numeric s1 from 3448. Both 36B4 and 36D4 copy
that same scalar before the read at 3704. In PS6302, s107 feeds v6
at 31C0 and 31D0. The overwrite at 31D4 follows both copies. Only
the vector and the saved EXEC mask must survive to the restore.

The PS6175 packet builder reserves index zero and keeps both sampled arrays
in the sorted light index space. Each view populates only its matching
dimension. The holes require nullDescriptor. The two counts share an upload.
The packet retains the pipeline, sets, uploads and light leases together.
The row 234 audit joins scene 13 and the shadow sample at CA0h and 900h
with the current projection at USER4+40h. It resolves remaining read-only
slots against the graphics tables and checks the actual view types.
The descriptor tests check the mounted pairs before recording. They do
not establish submission or the contents of the lighting targets.

PS6295 reads a uniform value from v0 into s107 at 27D8. The active lanes
copy those same bits back at 2820. The inactive lanes retain the original
value until the restore at 2840. The compiler checks both assignments at the
outer join and requires preservation of the saved mask and copied bits.
PS6329 stores only v42 at 1818. Its ADDTID address uses M0 and the lane id.
The store has no dependency on the v43 scalar spill bank.

For standard technique 0, tile 0, the mounted pixel code has FNV-1a
`db607c81f791ef74`. PS6175 loads the table through USER0+10h at 1FD0 and
the light buffer through USER2+1B0h at 1FF0. The row stride at 21A8 is
512 bytes. The two loads at 21B0 and 21F4 place fields +4C and +30 in
s11 and s36. Both low-24-bit fields gate the texture reads at 2914 and
291C. The high bytes retain their numeric meaning. Only the high byte
of +60 reaches 2844 and 2880.

The MV-08 pending batch holds the sorted numeric values and sampled leases
until frame acceptance. The [private input builder](../../crates/skylinevice-arena-host/src/post/native_lighting/tile_bank.rs)
uses the active recording key and each view's publication. It places one-based
texture ordinals in a private copy and leaves absent fields at zero. View
shape comes from the resolved texture. Both fields can lead to different
sample dimensions. The first MV-14 audit checks this path when PS6175 is
selected. The empty case requires
the previous numeric publication.

### Range 80 recording

The [row 234 recorder](../../crates/skylinevice-arena-host/src/sched/native_mainview/tile_draw.rs)
visits all 180 selected commands in engine order for either gate. It checks the
MV-08 allocation and reset again on the job command buffer, retains the
packet through retirement and checks light image publications and attachment
aliases. It loads the base mip of the scene colour, optional scene 10 and
read-only depth. The full colour extent is used for viewport and scissor.
Range 80 has no separate scissor update. An inherited narrower scissor
remains unverified. City87 admits 56 standard, 37 wetness, 52 underwater
and 54 global-glint recipes. Before resource checks the standard gate
admits 145 of 180 draws and the alternate gate admits 143 of 180. The recorder groups omissions by
cause and lists the tile, group, variant, call, recipe and pixel shader.
No completion for the whole pass is published.

The [reader audit](../../crates/skylinevice-arena-host/src/sched/native_mainview/tile_reader_audit.rs)
checks each pinned Wave32 program's two row loads, nine-bit shift, both
presence masks and the eight alternating table offsets. It follows register
definitions in instruction order. The SDWA compare to s35 writes only the
low mask word in Wave32. The 199 mounted programs match the
[reader hashes](../../crates/skylinevice-arena-host/src/sched/native_mainview/tile_readers.rs).
The 100 technique-zero pairs require both USER2+40h and +900h. The other 99
omit both. Every pair still reads scene 13, the projection and USER2+4C0h.

The lighting owner keeps one link per recipe and the most recent pipeline
for that link. A change of device, image, mounted pass or semantic lookup
invalidates the link. Fixed state and layout signature including array
capacity select the pipeline. Draw packets retain replaced pipelines until
retirement. Sorted records, F11 and matching projection uploads are shared
only within the current row. Per-draw descriptors and commands remain private.

All 240 mounted pixel programs have SPI_SHADER_COL_FORMAT 0x14. PS6175
exports compressed colour at 04A98 and one raw word at 04AA0. Scene 10 is
R32_UINT. City72 passed standalone validation with a float at location 1,
which would not match that attachment. City73 opts into a raw unsigned
export for location 1 only. Run `py -3.12 -B tools/shader/check_tiled_outputs.py target/lighting87 crates/sv-shader/evidence/tiled-lighting/city87.tsv`
against the locally lowered modules. The checker verifies the full recipe
list, both module hashes and both output types. All 199 passed. The output
type check rejected City72.
Live descriptor availability, recording, submission and visible lighting
still need a normal boot after the remaining implementation work.

### Exposure dependencies

The local luminance pair is allocated in the order of the 0386923C and
03869278 calls. PO-18 row 101 acquires both current generations together and
checks the reader tracker before sampling A. PS52 and PS53 consume B211E8EB
through the structured root at receiver +1C0 and the sampled alias at +28.
The constructor calls 014C9990 at 0394583A with the positive count at +29C
and stride eight. The separate +1C8 bank does not feed those two shaders.
The blur pass retains the initialized bank for both draws. No luminance data
is synthesized when PO-17 has not produced A.

[Range 157](../engine/boundary-coverage/live-anykyty/gridinputs-names.tsv)
now has native recorders for rows 99 and 100. Rows 97 through 101 share the
BF0D600, B3CF8F8 and B3CF8F9 gate. The optional grid skips to 03848B80 on a
dimension mismatch. The triangle has its own source and still runs there.
A failure during Vulkan recording propagates.

| Consumer | Source | Publication |
| --- | --- | --- |
| CS57 E8676FC2 | 0299374F calls 01BC6540, 02993770 stores the bank root at BF03728+28h | PO-16 +100h captures its backing. 038487FC reads the sampled view at backing +28h. |
| CS57 978FD5DD | Scene tuple G or A at rsp+310 or +2E0 | Compare extent to B3CF8B8 and B3CF8BC. |
| CS57 8C7DCC95 | 03FD01AF calls 0386A690, 03FD01BF stores BF0F158 | Check keyed backing against PO-16 +108h. |
| PS608 3F59FD49 | 03FD0439 calls 0386A690, 03FD0449 stores BF0F168 | Check keyed backing against PO-16 +F8h. |
| CS57 and PS608 DAAF2AC8 | Current inline view selected by 0091E330 | Lease the full 16 bytes and order the scalar read. |
| VS523 D5B8A0FD | Default opaque black texture | Sampled record from the texture registry. |

CS57 reads the 256-byte CF4E9150 block, dispatches B3CF8C0 by B3CF8C4 by 1
and writes a leased RG16F volume 32 slices deep. The luminance draw uses
technique 9C7F5BB2 and publishes the pair only after encoding the triangle.
PO-18 rejects stale generations and missing full writes. The current proof
accepts a full post attachment store in the same recording. Earlier compute,
copy or main-view producers still need their own completion evidence.
The mounted tests check stage selection, linking and lowering. They do not
establish live input availability or GPU results for these three stages.

Before another title run, finish the outstanding MV-14 light draws, upstream
image producers and downstream post and temporal owners. Keep the City38
loading-art capture as the last native observation.

## City36 through City38 material inputs

With SKYLINEVICE_DIAG_RSF_INPUTS=1 the first MV-08 row 93 checks the mounted
CS2705 and CS2706 code hashes before applying integer image hints. The audit
builds Vulkan pipelines and acquires leases without submitting either shader.
A successful pipeline build says nothing about the values read by the shader.

City36 resolved 13 of the 19 inherited CS2705 inputs. The frame reader selects
the CPU lane and ring generation for F75, A285, A146, A286 and A144. B10 and
B169 must match their current frame and placed records. B488 shares the
weathering reader. A pending publication cannot use these fallback readers.

City37 resolved 16. Row 89 now publishes F86 on the graphics table before
light capture. CS123 retains the same slice even when another input is missing.
F12 reads the CPU data at BE3CE20 directly, including the word at +9D8.
B11 checks the GBuffer2 semantic and uses transparent black only for a null
wrapper. Both typed pipelines built. The image captured at 147 seconds was
loading art. All 43 submitted RT scenes retired through epoch 1308.

[Eleven verified sites and cells](../../tools/ida/batches/tilebind/README.md)
connect B456 and F10 to the shared frame publishers. The original B456 branch
tests the bitwise intersection of BF5F4DC and BF5F4DE. A missing active texture
is an error. Only the other arm uses opaque black. F10 reuses the 48 by 16 byte
count/stride allocation at BDB0110. The private F11 projection uses the mip
extents at 036A53FF and the mode at 036A663A. CS2705 reads +DC at 1948h and
CS2706 reads +18 and +1C at 54h. Padding has no meaning outside those two
hash-checked consumers. Never publish this projection as the 544-byte block.

City38 resolved 18/19. B456 failed with a title read at 0x29. The legacy
+8 then +28 walk does not apply to a native scene publication. 04239E0A
creates target 26 and 04239E1B publishes its primary at BF1A4E0. The log
shows 160 by 90, format 3E (R8_UINT), usage 88. The follow-up reads the
opaque primary through the scene registry and checks its generation at
acquisition. This still needs live verification. Confirm the inactive opaque
black arm's numeric view class before using it with an unsigned shader.
Neither acquisition nor a successful build authorizes dispatch. In particular
the formatted buffers, output transitions and dependency on the mask writer
must be checked before passing the result to the lighting consumer.

The City38 log also shows PO-13 skipped with no temporal recorder and
missing LocalExposureA and LocalExposureD target publications. All 27 RT
submissions retired through epoch 1375. Loading art was still visible at
125 seconds. This timed capture does not establish a deadlock or identify
a single cause for missing world presentation.

## City35 diffuse argument reset

Both profiling arms at 0369E902 and 0369E943 call the same producer. The
MV-02 native operation runs once at range 63 and preserves the byte tests
B3EFE0C == 1 and B3EFEC0 == 1. In City35 the latter changed from zero
during startup to one. The retained indirect_diffuse_lighting selector
was 1. Variation 52 at 06304E9D selected effect 113 pass 68 CS518.
The mounted shader SHA-256 begins 3f1e3431573e3279. The one-group dispatch
at 0630506E only updates the raw argument view. The earlier 544-byte
diffuse upload to B3F0440 remains open. This is separate from the tiled
common record at B9AAE60. Both MV-02 rows remain partially owned.

The native writer uses two 12-byte Vulkan buffer updates with transfer,
storage and indirect barriers, retaining the validated allocation until
frame completion. The physical GPU test checked the whole poisoned
allocation including the unused words between the triples and both guards.
At epoch 1255, slot 1 generation 418, the writer and CS2705 audit resolved
the same 64-byte buffer at offset zero. RT serials 1 through 31 retired
through epoch 1285. The capture at 1274 showed loading art. Neither the
CS2705 atomic nor indirect final gather ran in this verification.

City35 also identified two inherited sample records by live pointer equality.
B10 matched D6FABC0 and D6FFDC0 through wrapper +8 and backing +28h.
B169 matched D6FF300 and B9AAB80 through that same chain. B10 has an
existing sampled_frame_color route at index zero. Check the actual pass
interval before leasing B169. The graphics table gaps A285, A286, A144,
F75 had live semantic IDs 475h, 479h, 240h and 12Dh at C036A9C, C036A9E,
C036A96 and C036B24. The existing compute_frame_buffer resolver can
snapshot those rows and select A146 from its rotating owner. Use only for
read-only buffer descriptors with no pending publication.

## City34 depth and inherited state

At epoch 1277, MV-08 resolved the R8_UINT B1112 input and the D551 alias of
the keyed 2560 by 1440 D32_SFLOAT_S8_UINT attachment. The constructor at
041FDDCA calls 01BC9780, then 041FDDCF publishes B9AAB98. This plane selector
is later used for stores even though the keyed image has no Vulkan storage view.

The keyed 0x76 C8 recipe now requests transfer source support. The optional
input audit copied the depth aspect through a device-local buffer into R32_SFLOAT
and restored the tracked transfer destination layout. The prior access was a
clear. A clear does not prove scene depth. No data was copied back in the
title. A separate Vulkan test wrote a rectangle of 15 depth values into the
scratch, copied back and compared all 703 pixels. The 688 unaffected floats
and all 703 stencil bytes survived. This test substitutes a transfer for
the conditional shader stores. The native recording still needs the actual
writer and its readers.

The first MV-08 graphics table snapshot, before draining deferred publications,
gave the following results for the 19 inherited inputs. Null slots show what
was absent in this table at this point. Some have separate CPU or GPU owners.

| Observation | Slots |
|---|---|
| Null | F75, F86, A285, A146, A286, B456, B488, B11, A144, F10 |
| View records without a resolved owner at the reader choke | B10, B169 |
| Grid buffer and texture family image | A501 (230400 bytes), B199 (R16_UINT) |
| Native image and buffer tokens | B183, A170 |
| Ring slice | F17 (480 bytes) |
| Constant records without a verified current upload | F12 (BE3CE20), F11 (B9AAE60) |

B10 and B169 both had null +18 and a valid +8 backlink. The backing extents
were 2560 by 1440 and 80 by 45 with engine formats 0x1D and 0x10. Resolve the
placed records by owner and pass lifetime before concluding their data is absent.
A285 and A286 have known projection rows at C032590 and C036140. See
[the frame rows](../engine/boundary-coverage/world62.md) and
[weathering slots](../engine/ps5-weathering-tiled-generators.md) for B488.

At 036A663A the original CPU writes zero at stack +23C. The payload at +160
is uploaded by 036A6712, putting this value at common offset DC. CS2705 loads
that field at shader offset 1948 before choosing the diffuse counter increment.
The native setup must preserve the frame's other common fields too.

City34 retired RT serials 1 through 44 through epoch 1320. The captured
frame at epoch 1309 still showed loading art.

## City33 initial material bindings

The native MV-08 audit joined the mounted tiled_lighting variation 2 to the
[engine publications](../../tools/ida/batches/tileoutputs/README.md) at epoch 1414.
With SKYLINEVICE_DIAG_RSF_INPUTS=1, match the CS2705 log's user[stage] and
8 times each SlotKey.dword to the local main bindings.tsv rows for effect 785,
pass 3 and stage 5-2705. A table F entry identifies the pointer before the final
load. Slots are observed identifiers on this build. They do not prove that the
inherited inputs have been populated.

| Binding | Shader source | Table and slot | Descriptor | Access |
|---|---|---|---|---|
| 0 | USER[2][0x120]+0x0 | F75 | StorageBuffer | read |
| 1 | USER[2][0x130]+0x0 | F86 | StorageBuffer | read |
| 2 | USER[2]+0x0 | A285 | StorageBuffer | read |
| 3 | USER[0]+0x180 | A146 | StorageBuffer | read |
| 4 | USER[2]+0x10 | A286 | StorageBuffer | read |
| 5 | USER[0]+0x40 | A501 | TexelBuffer | read |
| 6 | USER[0][0x1280]+0x0 | F12 | StorageBuffer | read |
| 7 | USER[0]+0x3a0 | B456 | SampledImage | read |
| 8 | USER[0]+0x640 | B10 | SampledImage | read |
| 9 | USER[0]+0xca0 | B183 | SampledImage | read |
| 10 | USER[0]+0xac0 | B488 | SampledImage | read |
| 11 | USER[0]+0x8e0 | B11 | SampledImage | read |
| 12 | USER[2][0x128]+0x0 | F17 | StorageBuffer | read |
| 13 | USER[2]+0x20 | B1112 | SampledImage | read |
| 14 | USER[0]+0x160 | A144 | StorageBuffer | read |
| 15 | USER[0]+0x4c0 | B199 | SampledImage | read |
| 16 | USER[0][0x12a0]+0x0 | F10 | StorageBuffer | read |
| 17 | USER[2]+0x60 | D551 | StorageImage | write |
| 18 | USER[2]+0xa0 | D559 | StorageImage | write |
| 19 | USER[0][0x1288]+0x0 | F11 | StorageBuffer | read |
| 20 | USER[2]+0x100 | D562 | StorageImage | write |
| 21 | USER[2]+0x40 | C549 | StorageBuffer | atomic add |
| 22 | USER[2]+0x50 | C557 | TexelBuffer | write |
| 23 | USER[0]+0xc0 | A170 | TexelBuffer | read |
| 24 | USER[0]+0x920 | B169 | SampledImage | read |
| 25 | USER[2]+0x80 | D558 | StorageImage | write |
| 26 | USER[2]+0xc0 | D560 | StorageImage | write |
| 27 | USER[2]+0xe0 | D561 | StorageImage | write |
| 28 | inline | static | Sampler | read |

The B9AAB38, B9AAB48 and B9AAB58 storage records select D558, D560 and
D561. Their 320 by 180 integer views share an extent. B9AABB0 and B9AABD8
select D559 and D562 on distinct 160 by 90 targets. The latter two pass
their backing to CS2706. City33 resolved all five leases and 160 by 90 by 1
groups. The sampled B9AAB70 is B1112. Its live slot still needs a sampled
image lease. B3F0408 at C549 resolves 64 bytes for the atomic at 0x19DC.
B3F0418 at C557 resolves 115,200 separate bytes for the formatted store
at 0x1A20. Verify the initial counter and formatted list view before dispatch.

D551 at USER[2]+0x60 is B9AAB98. This shares BF6DFC8 backing with the
depth target used by rows 234 and 239. Shader offsets 0x854, 0xD98, 0x12D8
and 0x1818 conditionally store floats after multiplying converted integers
by 0x37800080 (the float encoding of 1/65535). This is consistent with the
depth component of engine format 0x76 (D16 plus S8). The native owner may
use D32_SFLOAT_S8_UINT. Preserve unwritten pixels, D16 quantization and
stencil when transferring the result. A depth attachment view alone does
not provide a writable storage image. CS2705 was not dispatched.

The normal startup run used diagnostic caster omissions. The capture at
epoch 1439 showed loading art. RT serials 1 through 36 submitted and retired
through epoch 1449. These receipts cover RT and cannot validate the masks.

## City32b material tile arguments

MV-08 row 93 at 036A699A selects tiled_lighting variation 0 through B9AAAF2.
The [reset analysis](../../tools/ida/batches/tilereset/README.md) identifies CS2703.
The native job reads the mip extent from B9AABB8 and the triangle mode from B9AAEA1.
It replaces the deterministic shader writes with a 1,920-byte Vulkan buffer update
to BF6DFB0, retained for the frame generation. Barriers cover storage accesses and
indirect reads. The reset currently follows the registered MV-08 batch. Split the
batch at row 93 before adding a later operation that consumes the arguments.

The first run confused device support for dynamic rendering with an active scope.
The reset runs outside the completed scoped passes. At 036A7743/47 and 036A7799/9D
the sampled descriptors follow wrapper +8 to backing +0x28. The storage paths at
036A786F and 036A78A9 use the record directly. City32b resolved both 160 by 90
R32_UINT and R8_UINT source views and the matching 20 by 12 destinations.
The CS2706 USER2 offsets for source mask, source group, reduced mask, reduced
group and arguments were 0x20, 0, 0x50, 0x70 and 0x40. USER0[1288] resolved to F11
dword 593. These observations require SKYLINEVICE_DIAG_RSF_INPUTS=1.

[Initial material dispatch](../../tools/ida/batches/tileviews/README.md) CS2705
must first populate B9AABB0 and B9AABD8. B9AAAB8 binds the 16-word indirect
diffuse argument view B3F0408 there. CS2706 uses that semantic for B9AABC8,
the separate 120-command lighting view. Keep the bindings local to each dispatch.
The reduced lighting masks and active instance counts remain unproduced.

At epoch 1239, slot 0 generation 413, the reset recorded 120 records of
[720, 0, 0, 0]. The same frame submitted and retired RT serial 1. All 36 RT
submissions retired through 1274. A separate GPU test overwrote poisoned records
at two offsets and verified both vertex modes and surrounding guards. The title
capture at 1263 still showed loading art. Live indirect consumption and RSF
gameplay dispatch remain unverified.

### AnyKyTy alternate save

City-ref31 displayed the city at present 5372. Presents 5310 through 5359
averaged 0.995 FPS, 6,518 draws and 2,484 dispatches per frame. External label
time averaged 790 ms and execute idle 436 ms. These intervals can overlap.
The last partial present was 5539. Windows logged nvlddmkm event 153 at
16:39:52 and masterSemaphore.cpp reported VK_ERROR_DEVICE_LOST at 16:39:53.
The wait at line 352 and counter read at 280 identify detection points.
No GPU breadcrumbs were enabled to isolate a faulting operation.
The save change prevents a controlled comparison with the previous black frame.

## City31 tiled scene inputs and reference comparison

The longer City30late diagnostic used the same raw scene presentation as City30.
The eight output PNGs at epochs 1531, 1562, 1651, 1801, 1952, 2101, 2253 and
2401 all had maximum RGB zero after UNORM conversion. The ordered UI fade
sampled zero. The game counters at E7C53BC and through E7C53C8 advanced
2331 to 2340 and 2330 to 2339 over four seconds with stable camera matrices.
All 2,380 RT submissions retired by epoch 2638, including 1,150 dual-scene
frames. This rules out a process-wide stall during those samples. It does
not prove simulation progress, a completed fade or nonzero HDR scene texels.

[Canonical tiled sites](../../tools/ida/batches/tilelights/README.md) connect
the MV-08 candidate argument writer to the MV-14 row 234 consumer. The new
audit runs once with SKYLINEVICE_DIAG_RSF_INPUTS=1 on the selected unowned row.
Both City31 and City31b resolved RGBA16F scene colour, R32_UINT scene 10,
D32_SFLOAT_S8_UINT depth, 1920 bytes of indirect storage and 60 mounted
graphics recipes each for standard, wetness and underwater. Gate (1, 0)
excludes global glints. Tile 29 follows tile 12. Each selector pair reuses
the same argument offset. Only mode 2 root 9 gained INDIRECT_BUFFER usage.

The original 036A78E3 binding and 036A7AA6 dispatch select tiled_lighting
variation 3, selector 1, mounted pass 4 CS2706. The writable storage buffer
at USER[2]+40h is the candidate argument output. Recover the remaining
bindings, verify the dispatch and its compute-write to indirect-read barrier,
then execute the paired draws and inspect colour before PO-13. Row 234
was unowned in City31. See [range 80 recording](#range-80-recording) for
the current implementation. No live draw or RSF provider execution is claimed.

City31 hit the verified 08BD3A40 frame watchdog during epoch 1319 with a
compiler running. City31b without compiler load reached epoch 1353 and
retired 70 of 70 RT submissions before timeout. Its normal primary at epoch
1300 still showed loading art. Both used the diagnostic caster omission.
Local evidence lives under target/ps5-kyty-city31*.log*, target/city31b-frame.png
and target/city30late-fade.tsv.

### AnyKyTy alternate save

City-ref31 started at 16:32 Berlin time on December 15 with measure mode,
default label polling, import logging and PSVI off. This conversion includes
the existing watchdog patch. Automatic loading failed and the user selected
a different save. A city with buildings, construction cranes and a visible
tip was confirmed at present 5372. The sampled ordered UI fade was zero,
while the PO-25 blur scalar reached one with the world visible. Neither
scalar alone identifies the cause of the native black frame.

At engine counter 6966 the reference selected (1, 0) and selector pairs
(0, 1) four times. All eight groups of 30 recipe cells were populated.
B9AABC8+8 (through the wrapper) pointed to the BF6DFB0 root with count 480
and stride 4. Both scene pairs shared backing within each pair at wrapper
offset 8. Native recipes and buffers instead live in host registries.
These samples agree on input selection across different saves. They cannot
establish identical camera, scene contents, frame timings or successful writes.

The local frame profile 2026-12-15_16-32-15, inclusive presents 5310–5359,
averaged 0.995 FPS with p90 1147.898 ms, 6518 draws, 2484.44 dispatches,
211.4 forced guest flushes and eight compiles total. External label waits
averaged 790.31 ms per frame, notification waits 24.29 ms and execute idle
436.42 ms. Timelines overlap. See target/city-ref31-window.json and
target/city-ref31-counters.tsv. Engine counters and presents are distinct.

## City30 scene diagnostic

The [opt-in scene view](../howto/boot-howto.md) reads BF1A3A0 by native publication identity at presentation. Before a layout was tracked it left the primary unchanged. At epoch 1382 range 81 selected the same 2560×1440 RGBA16F image seen in native PO-13. MV-15 recorded horizon lights and 65 immediate draws. The debug path blitted the image to the primary before the overlay. At epochs 1397, 1401, 1410, 1423 and 1434 the saved PNGs were identical with RGB maximum zero. This is an 8-bit display conversion, not a floating-point readback. The run did not reach a second RT scene.

The title fades into the world from black after loading. Two asynchronous reads near 1428 and 1433 found AF0AD7C = 0 (ordered UI fade at 05251F3D) and BF0D460 = 1 (PO-25 blur weight). The first gate would skip its quad at that value. Neither field is established as the world fade. Do not equate an early black capture with a renderer stall. Compare the normal primary and the scene source through the end of loading and the later camera transition. Account for the skipped MV-10 through MV-14 work and the diagnostic caster exclusions when evaluating the source.

## City29 scene colour

The [scene pair batch](../../tools/ida/batches/scenepairs/README.md) follows the initial seven-field record from 038389B7. At range 137 the primary A and storage companion B are leased together from one native scene publication, with a unique allocation generation independent of output resize. The same step saves the identities of D and E. At range 143 the keyed owner supplies D and the placement owner resolves E as a storage view of that allocation. E retains both leases. A missing E leaves the sampled D available for independent inspection.

At epoch 1404 of City29b, view 15, the PO-13 G/A selection resolved A. No native PO-12 draw had published the rotation at 03841647. The sampled image was RGBA16F at 2560×1440. The Vulkan reader tracker reported colour and motion in COLOR_ATTACHMENT_OPTIMAL and depth in DEPTH_STENCIL_READ_ONLY_OPTIMAL at mip and layer zero. These observations identify native resources. They do not prove which branches ran in the original renderer or that the native chain completed the corresponding writes.

Before evaluation, account for the omitted PO-05 through PO-12 effects, verify the motion convention and depth writer, establish previous-frame history, and transition the leased images on the evaluation command buffer. The output must go to the engine-selected destination with its downstream readers and lifetime. Keep RSF evaluation disabled while those dependencies are incomplete.

## City28 camera and sampling

At PO-13, view 15, epoch 1335 the TAA2 receiver reported 2560×1440 at both +44/+48 and +4C/+50. The 3840×2160 global request belongs to a different stage. Preserve both sizes until the full-resolution consumer is identified.

The scheduler selects a 0x730-byte row at DCC8350. The view at +40 and projection at +80 follow the product in 01959C50. Check the +C0 basis in both inverse orders before using it. For the centered, zero-jitter case the vertical angle is twice atan(1 / P11). At 1335 this gave 0.83644855 radians, matching +6D8 converted from degrees. A later City27 sample gave 27 degrees. The angle varies. Near and far project to 0 and 1. Verify viewport depth mapping and the actual depth writer independently.

At 1337 the inverse check failed. The capture excludes inconsistent transforms. The current absolute residual limit is 0.001. A later City28 sample reached 0.000989 with translations around 2500 units. Check numerical error and camera publication timing before drawing conclusions about the failed pair. No previous matrix can be inferred from the other scheduler slot.

### Mode-6 projection jitter

The [seven verified sites](../../tools/ida/batches/taajitter/README.md)
connect TAA2 raw XY to the projection. For a nonzero pair, the native
capture checks the selected owner +0C pair against raw XY times (+2, -2).
It divides that pair by the camera +720 dimensions rounded with
truncation after adding 0.5. Both dimensions must match the render
extent at owner +44 and +48. The result must match +708 and the third
projection row. A separate +6F8 lens shift is still unsupported.

The capture retains the original projection and computes the inverse of
the centered projection. Zero raw jitter still requires a centered matrix.
This is checked against synthetic nonzero fixtures and the City27 camera
sample. A live nonzero match and the provider's motion convention remain
open. Owner +1C is overwritten at 062EAD4C during the producer update.
It cannot establish which previous frame completed. The PO-13 diagnostic
reports independent image and size results even if the owner or mode
read fails.

The pinned [RSF Rust change](https://github.com/KillerPixelCrew/ReScaleFrame/commit/8eb08fc1067838cba1539986a89416b8ae59fceb) exposes `rsf_vkhost_render_config` for the active temporal session. Supply the record size, require success and compare output dimensions before consuming jitter phases and LOD bias. It cannot plan the first frame. The Vulkan presenter now accepts GAMEPLAY with the same settings checks as FLIGHT. SkylineVice has not enabled frame generation or called an SR provider.

## City27 native input observation

Enable `SKYLINEVICE_NATIVE_POST=1` and `SKYLINEVICE_DIAG_RSF_INPUTS=1` for the native PO-13 observation. The capture runs before the nested row 67 call and logs the first combination of view, mode, phase byte and available inputs. The observer retains image leases through inspection only. It submits no commands. See the [verified sites](../../tools/ida/batches/rsfinputs/README.md).

City27 job 15, view 15, epoch 1309, segment 0 selected mode 6 with owner `0B3D2DB0` and phase byte zero. That byte selects the regular +68 arm at `0384295B` in the original code. The native translation sampled these values together in `target/ps5-kyty-city27.log.err`.

| Input | Observation | Remaining check |
|---|---|---|
| Colour | The scene seed at BF1A3A0 has a 2560×1440 RGBA16F sampled view and transfer-source usage. | Follow the scene tuple through the by-reference calls and the swap at 03841647. Input +00 selects G or A and had no published target. |
| Depth | BF1A428 resolves to scene attachment 5, a 2560×1440 D32S8 image with a separate depth sample view and transfer-source usage. | Verify writer, polarity and both aspects in shader-read layout before evaluation. |
| Motion | D6FABE0 resolves to a keyed 2560×1440 RG16F sampled image. | Confirm direction, scale, camera contribution, jitter and last write. |
| Camera | Scheduler row and post bank 0, near 0.15, far 10000, scaled lens 0.8364486, raw jitter (0,0), raw reset and nested flags zero. | Confirm projection, transforms, previous frame, jitter units and history reset. The +38 scalar 10.801001 is not verified exposure. |
| Output | The engine requests 3840×2160. The boot also logged a 2560×1440 TAA2 transient pair. | Establish the exact destination and downstream reader. PO-27 vslot +40 is a separate late output operation. |

The earlier [RSF Rust branch change](https://github.com/KillerPixelCrew/ReScaleFrame/commit/cea5c73c4fac04f29ddb42815f38d31f71a5674f) exports the Vulkan host API and extracts D32S8 depth to R32F for direct SR. The extraction passed a 703-sample GPU round trip on an RTX 5080. Split FSR4 still needs an R32F input. The City27 boot predates that runtime change and did not invoke a provider.

## Earlier static evidence

For a new trace, use [Zword](../howto/zword.md) to inspect the entry at 03837D00 and call site at 0384295B and verify the call and input record against the original ELF. The ReScaleFrame links point to a historical comparison revision that contains all six referenced files. The original scratch checkout is unavailable and its exact revision is unconfirmed. Verify the current submodule before implementation.

The retail executable contains a selectable PlayStation PSML reconstruction pass. The frame function at `0x03837D00` assembles an engine input record and invokes the active reconstruction object at `0x0384295B`. Mode 5 installs the object whose virtual method records commands through `libScePsml_mfsr2`. This is a static engine call chain with a returned target and a downstream reader of that target's backing. The mode selected in a live frame, the exact library algorithm, and the complete image conventions still need verification.

A Rust adapter can call ReScaleFrame's native Vulkan super-resolution C ABI directly on the engine's Vulkan device and command buffer once the input contract is recovered. The Rust `rsf-upscaler` crate supplies input checks and conversion concepts. The provider implementation and Vulkan resource ABI live separately in `ReScaleFrame.Runtime`. The insertion point is the engine-owned input assembly and result handoff around `0x0384295B`, before `0x062E6C60` unwraps engine resources into console descriptors and appends console commands. This investigation used static evidence. [Native Vulkan ABI](https://github.com/KillerPixelCrew/ReScaleFrame/blob/e7b96e2af31a3e38146fb0642f5e1138a56c34a8/runtime/orchestrator/include/rescaleframe/native_sr_vulkan.h)

## Retail call chain and lifetime

- **Selection and setup.** `0x064B13B1` publishes `0x0B3D2B70` to active-object pointer `0x0B3D2138` on the mode-5 path. The mode switch at `0x064B0A54` also selects this object for 5 and a distinct object at `0x0B3D2DB0` for 6. `0x02AFC340` initializes the mode-5 object and installs vptr `0x0A34C440` at `0x02AFC38B`. The vtable's (+0x68) slot at `0x0A34C4A8` relocates to `0x062E6C60`. `0x062E5EE0`, `0x062E5F50`, `0x062E6450` and `0x062E6750` cover platform setup, provider construction, engine target creation and teardown. Construction queries memory requirements and creates two PSML objects at owner offsets `+0x98` and `+0x90`. The latter is the per-frame recording handle. The second object's setup passes the first handle and the string `MainCTX` (VA `0x09C64428`). PSML setup and recording test the cached result of `sceKernelHasTrinityMode`. This establishes a hardware-gated path.
- **Frame input producer.** In `0x03837D00`, `0x038420E5` starts filling the relevant input fields at `rsp+0xD90`. `0x038428F3` reads the active object, and the regular arm calls its (+0x68) slot at `0x0384295B` with that record and result storage at `rsp+0x9C0`. The alternate caller arm at `0x03842920` invokes (+0x80) and takes the object's target records. The engine can therefore choose a branch without executing the regular PSML dispatch. The PSML method also has a platform-gated arm at `0x062E79E9` returning the object's records.
- **PSML recording.** On the regular arm, the method checks engine resource ranges and calls `0x0023F890` for input references at `0x062E6DA4`, `0x062E6DE6`, `0x062E6E28` with operation `0x83` and for the selected destination at `0x062E6E7B` with `0x85`. It unwraps the resources and assembles the PSML packet. With pending 24-byte records, it sorts/groups and records them via `0x0250B00` and `0x000227E0`, then clears the pending counters before calling `0x043875A0` at `0x062E7180`. The wrapper queries the dword requirement through NID `ZLL31lzzxr4`, checks remaining capacity and can invoke a growth callback. It returns `0x8A810006` for insufficient capacity. It then calls NID `lrJwpLjKXRc` with the handle, a writable range and the packet, advancing the command cursor by four times the returned requirement only on success. The title method performs renderer-state invalidation after this call and does not branch on its immediate return value. This proves CPU recording order and command storage behavior. A submit site and GPU completion point are unresolved. [Import inventory](../../evidence/ps5-library-sites.tsv) · [Engine resource operations](../history/ps5-clear-contract.md)
- **Result and reuse.** `0x062E6450` creates target/view records retained by the object at `+0x58/+0x60`, `+0x70/+0x78` and `+0x150/+0x158`. The regular method copies `+0x150` into `+0x88` and selects it when present, otherwise taking `+0x58`. The method returns a 56-byte group from `+0x58` and `+0x70`. The caller installs that group into its working render records at `0x03842D56–0x03842D76`. One downstream arm loads the returned primary record at `0x0384351B` and reads its backing at `0x0384352B`. Another consumer reads the returned group at `0x03844D2B`. Slot (+0x30) exposes backing view data through `0x062E69C0`, with a separate caller at `0x03841100`. These are engine consumers of the returned targets. The first shader sampling the selected PSML destination and its identity relative to the returned primary record still require tracing. The targets and PSML contexts persist beyond the invocation. The CPU packet is stack-local. The exact history surfaces, aliasing and producer-to-consumer GPU lifetime are open.

## Frame contract

The title column records the engine input packet and the PSML method's use of it. Field names are candidates where the producer's semantics are still open. ReScaleFrame uses `rsf_srvk_setup`, `rsf_srvk_frame` and the size/versioned `rsf_frame_record` and `rsf_camera_frame`. The Rust `GameInputs` only carries render/output extents, motion metadata and presence flags for jitter, depth and exposure. `Backend` only returns capabilities. Its Unreal clip and motion helpers are examples of a measured convention for another engine. [Rust input checks](https://github.com/KillerPixelCrew/ReScaleFrame/blob/e7b96e2af31a3e38146fb0642f5e1138a56c34a8/runtime/backends/rsf-upscaler/src/lib.rs) · [C frame record](https://github.com/KillerPixelCrew/ReScaleFrame/blob/e7b96e2af31a3e38146fb0642f5e1138a56c34a8/sdk/game/include/rescaleframe/game_frame.h)

| Input | Retail evidence and limits | Native Vulkan provider |
|---|---|---|
| Color and output | Input `+0x00` comes from one of the frame's working targets at `0x038420E5` and is a likely scene-color input. PSML packet `+0x08` receives its backing descriptor, while packet `+0x00` receives the chosen output descriptor. Verify the input writer and output's first texel reader, HDR/pre-exposure domain, format, tonemap and UI ordering. | The common implementation requires render-sized `RGBA16F` input and output-sized `RGBA16F` engine output. Providers record to a private output, then copy to the engine output after a successful evaluation. |
| Depth and motion | Input `+0x08` comes from `0x0BF1A428` and input `+0x28` from `0x0D6FABE0`. The method unwraps both and performs read-side resource bookkeeping. The depth/velocity assignment, formats, depth polarity and range, velocity direction, units, Y sign, encoding, zero sentinel, camera contribution and whether jitter is baked in remain open. The packet also receives an optional descriptor rooted at `0x0BF03A88`. | Common path accepts `D32_SFLOAT` or `R32_SFLOAT` depth and `RG16F` motion. DLSS and XeSS require `R32_SFLOAT` plus transfer-source inputs for staging. The adapter needs actual near/far and vertical FOV, explicit inverted/infinite flags and a jittered-motion flag. FSR gets motion scales in the SDK dispatch, XeSS sets velocity scale, and this DLSS path declares camera motion included. Decode biased storage or compose camera motion in a GPU pass if the recovered convention requires it. |
| Projection jitter | Vtable (+0x48), called at `0x00A77E8F`, resolves to `0x062E69D0`. It uses `(index & 31)+1` in base-2 and base-3 radical inverses, stores previous/current components, and produces (x-0.5, 0.5-y). It also derives a pair using factors `(-2,+2)` and a frame-to-frame difference. `0x019724E3` reads the derived current pair from the selected object. `0x062E6F87–0x062E6FB0` copies the centered current pair from owner `+0xE0/+0xE8` into PSML's packet. This establishes the sequence and signs at the PSML boundary. Verify the camera projection application and pixel-space signs for the replacement. | Frame record takes current/previous jitter in render pixels and, where required, unjittered projection and current-to-previous transforms. Use the actual view rect. The title's 32-phase PSML sequence is evidence to preserve and validate before changing jitter policy. |
| Exposure and camera time | At `0x062E6FB5–0x062E7007`, the provider packet gets a scalar of `1.0` by default, or `1.0 / owner[+0x148]` when flag `+0x144 == 1`. Its exposure role is inferred. Caller `0x038420ED–0x03842178` fills input `+0x38` with a global scaled by 1000, and a per-view pair from `+0x6D0` reaches packet `+0x5C` via input `+0x40`. A nearby scalar is converted by `pi/180`. Trace the producers and consumers before assigning frame time, projection planes, or FOV. | Record needs a positive delta in milliseconds and valid projection scalars. Frame takes positive `pre_exposure` and can describe an optional floating 1×1 sampled exposure. Native FSR passes pre-exposure and enables auto exposure at create. XeSS uses reciprocal pre-exposure, and DLSS supplies pre-exposure with auto exposure. Match the color domain before choosing these inputs. |
| Reset and history | Packet byte assembled at `0x062E7017–0x062E7027` is 1 when owner `+0x108 == 0`, else upstream input `+0x3D`. The producer at `0x03842187` inverts a per-view byte. This is a reset candidate. Trace its camera cut, resize, view switch, mode switch and missed-frame writers. | Send the explicit engine reset and stable frame, session, view and resource-generation IDs. Native providers also invalidate their history on discontinuities. XeSS checks active-size changes too. |
| Extents | Vtable (+0x58/+0x60) resolve to `0x062E6B90/0x062E6C50`. The first scales/truncates a pair by mode using `0x09AB8C20` (roughly 0.76923, 0.66667, 0.58824, 0.5) and has a 3840×2160 special case that returns 2240×1260. The second copies the input dimensions. `0x064FE176` calls the engine extent router `0x02AFC120` with both size-pair destinations. Setup keeps four dimensions at `+0x110..+0x11C`; target creation uses the latter pair and dispatch copies the first. Verify actual view rectangles and allocations per active mode. | Use the provider's plan and engine allocation policy together. The common FSR/DLSS implementation checks against its planned sizes. XeSS checks its queried render-size range. The ABI describes full level-zero images, so pooled larger buffers or nonzero render-rect origins would need views/resources or GPU preparation compatible with the chosen provider. |

## Packaged evidence and identity limits

- The ELF declares `libScePsml_debug.prx` and imports nine NIDs under `libScePsml_mfsr2`. Seven go through tail thunks `0x04387530–0x04387590` with title callers in setup and teardown. The other two are the direct calls in the recorder. On Trinity, `0x062E5F01` calls `sceSysmoduleLoadModule(0x137)` and checks for a negative result before invoking the first PSML thunk at `0x062E5F0A`. Returns of zero or `0x8A8A0002` from the thunk set bit `0x10` in the support byte passed by the caller. The local title's `sce_module` directory lists `libc.prx` and `libSceNpCppWebApi.prx`. Firmware implementation and the exact relationship between this mode and a particular PSSR revision or AMD SDK algorithm are unverified.
- In the wrapped records of `shaders.rpf`, relevant leads include `TemporalAA:CS_ApplyTemporalAA` at archive marker `0xD73BD8B`, `TAA2:CS_TAA2_Resolve` at `0xD73F67E`, `TAA2U:CS_TAA2_Resolve` at `0xD743F82`, `PS_TAA2_SpatialUpscale` at `0x7D360A5`, `TAA_Utilities:CS_SceneColorTemporalResolve` at `0xD7494A6`, and `ComputeLuxCompressionInfoSmoothWithPSSRExposure` at `0x8C0FD24`. These are archive offsets. They attest to packaged programs and provide leads for the engine path and exposure writer. Dispatch edges and whether these shaders feed or replace the PSML path remain open. The ELF string `TemporalAA` at `0x09C5D1EB` is passed to `0x03948FC0` at `0x062B6CFE` and that result is stored as a global. A menu label, a technique registration, or an SDK name alone cannot identify the active per-frame provider. [Shader archive census](../engine/ps5-shaders.md)

## Adapter and GPU ordering

`rsf_srvk_create/plan/evaluate/retire_commands/destroy` form a C ABI for Rust FFI. Setup includes the existing Vulkan instance, physical device, device and function resolvers plus an absolute runtime directory and mode configuration. Build support and the selected vendor runtime must be available. The pinned implementation routes FSR2/FSR3 through `amd_fidelityfx_vk.dll` and `ffxDispatch` on the supplied command buffer, XeSS through `xessVKExecute`, and DLSS through Vulkan Streamline `slEvaluateFeature`. Native XeSS has pre-device requirements queries and DLSS requires an early shared Streamline session and admits one owner. FSR4's separately named Vulkan SR path is a split interop path with D3D12 resources and an ordered handoff. It does not fit the same direct recording contract. [Build configuration](https://github.com/KillerPixelCrew/ReScaleFrame/blob/e7b96e2af31a3e38146fb0642f5e1138a56c34a8/runtime/orchestrator/CMakeLists.txt) · [Common implementation](https://github.com/KillerPixelCrew/ReScaleFrame/blob/e7b96e2af31a3e38146fb0642f5e1138a56c34a8/runtime/orchestrator/src/native_sr_vulkan.cpp) · [FSR4 bridge ABI](https://github.com/KillerPixelCrew/ReScaleFrame/blob/e7b96e2af31a3e38146fb0642f5e1138a56c34a8/runtime/vulkan/fsr4/bridge_api.h)

Create the adapter around the engine's logical scene resources and view state. After their last input writes, record native transitions/dependencies for sampled inputs in `SHADER_READ_ONLY_OPTIMAL` and the destination in `TRANSFER_DST_OPTIMAL` with compatible usage and the correct queue ownership. Call the provider outside a rendering scope, then make the output copy visible to the engine's next consumer. The provider records only. The engine submits, serializes provider use, and holds all referenced images and provider state until GPU completion. The ABI requires submitting an evaluated command buffer even on failure or retiring the context instead of reusing it. Retire command-owned descriptors/views after completion and reset of every prior use of that buffer. Drain referencing work before destroy or live reconfiguration. Preserve the engine's output handoff so all downstream consumers receive the intended surfaces. The startup path supplies no verified live reconstruction frame yet.

## IDA handoff

Retail ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. References below are ELF VAs. The executable PT_LOAD maps file offset `VA + 0x4000`. The table entry `0x0A34C4A8` is verified by an `R_X86_64_RELATIVE` record with addend `0x062E6C60` at ELF file offsets `0x0B74FCF0–0x0B74FD07`. The entry for jitter is `0x0A34C488 → 0x062E69D0`; entries for extent resolution are `0x0A34C498/0x0A34C4A0 → 0x062E6B90/0x062E6C50`. Preserve existing names and record the suggested roles in repeatable comments where appropriate. REA bound the ELF by digest. Its IDA xref request returned malformed producer data, so the call chain here was independently reconstructed from ELF disassembly, PC-relative references and relocations.

| ELF VA | Original bytes | Suggested name or annotation |
|---|---|---|
| `0x03837D00` | `55 48 89 E5 41 57 41 56` | `RenderFrameWithTemporalReconstruction`, enclosing engine function |
| `0x038420E5` | `48 89 8C 24 90 0D 00 00` | Store first engine surface in reconstruction inputs |
| `0x0384295B` | `FF 50 68` | Invoke active object's frame reconstruction with engine inputs and result storage |
| `0x03842D56` | `C5 FC 10 8C 24 D8 09 00 00` | Read returned reconstruction target group |
| `0x02AFC349`, `0x02AFC38B` | `48 8D 0D F0 00 85 07`, `48 89 0D DE 67 8D 08` | Load `PsmlReconstructionVtable` and install on `PsmlReconstructionOwner` |
| `0x064B13B1` | `4C 89 35 80 0D F2 04` | Publish PSML object to `ActiveReconstructionOwner` |
| `0x062E5EE0`, `0x062E5F50` | `55 48 89 E5 53 50 8A 05`, `55 48 89 E5 41 57 41 56 41` | `InitializePsmlPlatformSupport`, `CreatePsmlReconstructionContexts` |
| `0x062E5F01`, `0x062E5F0A` | `E8 FA 07 C8 02`, `E8 21 16 0A FE` | Load sysmodule `0x137` and query PSML support on the gated path |
| `0x062E6450`, `0x062E6750` | `55 48 89 E5 41 57 41 56 41`, `55 48 89 E5 41 56 53 8A` | `CreatePsmlReconstructionTargets`, `ReleasePsmlReconstructionResources` |
| `0x062E69C0`, `0x062E69D0` | `48 8B 87 50 01 00 00`, `48 63 05 11 06 3D 08` | `GetPsmlReconstructionTargetView`, `AdvancePsmlReconstructionJitter` |
| `0x00A77E8F`, `0x019724E3` | `FF 50 48`, `C5 FB 10 44 C3 0C` | Call jitter update and read derived jitter pair, respectively |
| `0x062E6B90` | `55 48 89 E5 41 57 41 56 41` | `ResolvePsmlScaledExtent`, with scale table at `0x09AB8C20` |
| `0x062E6C60`, `0x062E7180` | `55 48 89 E5 41 57 41 56 41`, `E8 1B 04 0A FE` | `RecordPsmlReconstruction` and its call to the command append wrapper |
| `0x062E7017` | `41 83 BF 08 01 00 00 00` | Select PSML packet flag from owner and per-view byte; reset candidate |
| `0x043875A0`, `0x043875CB`, `0x0438764A` | `55 48 89 E5 41 57 41 56`, `E8 80 15 BE 04`, `E8 11 15 BE 04` | `AppendPsmlMfsr2Commands`, dword query and bounded write sites |

The next evidence needed for integration is the writer and resource format for each input, the projection and velocity conventions, exposure domain, the reset cause, the selected output's first shader reader, and the batch dependency that makes its texels available. The static path supports planning a native engine adapter. The report leaves the live provider and title path unverified.
