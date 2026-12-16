# City103 tiled lighting input comparison

The first MV-14 report in City100 and City103 covers the same 145 draws in
143 groups. The other 35 draws did not reach this binding check. All 180
were omitted in City103. Five inputs now resolve on each of the 145 draws.
Missing input occurrences fell from 3,149 to 2,424 and distinct missing
slots from 39 to 34. No missing slot increased in frequency.

| Live slot | Hash | Engine source | City103 |
|---|---|---|---|
| A148 | 9280A9BF | Third post default, rotating worker root | Resolved |
| A153 | BD93BF83 | Row 189 particle grid, 384 bytes | Resolved |
| B173 | 861C93F6 | Primary texture at 0C036B58 | Resolved |
| B195 | 3E8038DB | Primary texture at 0C036B08 | Resolved |
| B428 | BB02FEF2 | Wrapper at 0C042D10, matching record | Resolved |
| B192 | 410A2FC7 | Wrapper at 0BF1A518 | 145 missing |
| B193 | 38DC0F51 | Wrapper at 0BF1A528 | 19 missing |
| B194 | F10E2D76 | Wrapper at 0BF1A538 | 145 missing |
| B198 | FB389415 | Wrapper at 0BF1A530 | 19 missing |

The [retail loads](tilesources-names.tsv) distinguish direct textures from
wrappers. The latter use +8 to find the backing, then +28 for the view.
The four remaining wrapper routes report null inputs. This does not show
which selector or publication is absent. Check the producer and its frame
lifetime before accepting a view. No replacement texture is substituted.

## Reproduce the join

Set SKYLINEVICE_DUMP to the mounted package and SV_TILE_ROUTES to an
absolute output path ending in city103-routes.tsv under target. The mounted
test linked 199 of 240 pairs. Its synthetic slot numbers are local to the
test. Match effect, variant, tile, binding, stage, table and offset to
recover semantic hashes from the live report.

```powershell
cargo test --release -p skylinevice-arena-host --lib mounted_lighting_pairs -- --include-ignored --nocapture
py -3.12 -B tools/census/tile_semantics.py target/city103-routes.tsv target/ps5-kyty-city103.log.err
py -3.12 -B tools/census/tile_binding_delta.py target/ps5-kyty-city100.log.err target/ps5-kyty-city103.log.err
```

The staged executable matches City100. These changes are inside the native
arena library and leave PE isolation at 3,243 of 5,116 sites. Neither a
linked pair nor a resolved resource establishes a completed Vulkan draw.

## City105 empty scene views

The four unresolved wrapper reads have an explicit zero case. With a valid
wrapper and no backing at +8, the original code clears EAX and rejoins the
same semantic bind. City105 matched the following binding numbers in the
per-draw `empty_scene` sets to the resolved table entries on generation 426.

| Slot | Clear | Rejoin | Draws |
|---|---|---|---:|
| B192 | 009285B5 | 0092813E | 145 |
| B193 | 009285FF | 0092844E | 19 |
| B194 | 0092AB21 | 0092A9BE | 145 |
| B198 | 00930D84 | 00930C5E | 19 |

The [source selector](../../../../crates/skylinevice-arena-host/src/sched/native_mainview/tile_scene_views.rs)
requires both semantic selectors to match, a null table input, and a
nonzero wrapper. A missing wrapper or a populated backing with no sampled
record remains unresolved. Only devices with nullDescriptor enabled can
accept this case. The descriptor writer checks the fragment stage, scalar
2D float shape and exact offsets again. It rejects a collision with any
acquired image. Empty inputs have no image lease or barrier.

The same 145 draws lost 328 missing input occurrences, leaving 2,096 across
30 slots. No new or increased misses appeared. The first MV-14 report still
omitted all 180 draws and issued no pass receipt. This verifies selection,
with descriptor writes and GPU consumption still unverified. Compare the
City103 and City105 logs with the binding delta command above.

## City110 water samples

[Retail selectors](waterfeedback-names.tsv) in 009327F0 combine the low byte of
the caller phase XOR 1 with BF5F4DE and BF5F4DC. Caller 0093211C derives the
phase from a comparison with 43. A zero intersection of the two shared
flags forces E769EF0 for B202, B203 and B469 even without the caller argument.
B203 also selects that default for a zero wrapping sum of the indexed
BF63C78 and BF63C80 counts. Otherwise the active child requires the phase.
The native path only fills missing slots and checks both semantic lookups.

B201 already carries a record. At 00931FC7 the last grid selects the child
of BF69328 when BF5F4DC equals one, bit zero of BF5F4DE is set and the
ordered float comparison succeeds. Otherwise the source is E3D1C40.
Only an exact record match can use this route.

City110 versus City109 kept all 145 diagnosed draws. The binding delta
proved B201 on 52 and B203 on 145. Missing occurrences fell from 2,096 to
1,899 across 28 slots with no increased misses. B202 and B469 reached
the phase-dependent branch. Recover the caller value before choosing the
active or default texture. The first generation (413) still omitted 180
draws and produced no pass receipt.

## City111 scene samples

The [retail sites](sceneinputs-names.tsv) link the mounted stage offsets to
packed read identifiers from 0252BFE3 and the direct registrations at
029924D8 and 0394A4B2. The two indexed records were present in City110
with no registered owner at +18h. The fragment reader now shares the
publication selector and verifies the exact incoming record. Null slots
take separate routes after the pending publication check.

| Slot | Byte offset | Source |
| --- | --- | --- |
| B493 | fragment 0xc40 | B9AACD0 indexed by B9AAE58 |
| B494 | fragment 0xf40 | indexed B9AACB0 or B9AAC10 according to B9AAEA4 |
| B492 | fragment 0x9c0 | BF1A400 child for mode one and bit five, otherwise E769EE8 |
| B212 | fragment 0x2e0 | C37AB28 with E5401E0 only for a null texture |
| B889 | table 1 0xa0 | E769EE8 or the signed E6B6FEC bank after 036B5FCD and both out-of-line branch checks |
| B628 | table 1 0x100 | B9AAB60 child, also read at CS124 USER[4]+150h |

City111 resolved B212 on three draws. Across the same 145 draws, 27
slots and 1,896 misses remained. B492 selected an unplaced backing.
B493 and B494 resolved keyed R32_UINT and R8_UINT respectively, while
the shader requested float. Keep the component checks. B889 and B628
remained null. The initial implementation incorrectly required Vulkan
vertex visibility for table 1. The table identifier alone cannot identify
the consuming shader. Both table 1 entries above describe engine slots.

## City112 table 1 fragment reads

The mounted pair audit logged Vulkan stage flags separately from engine
table IDs. All 199 linked pairs read B889 and B628 in the fragment stage.
The 41 unsupported pairs did not supply this evidence. The semantic route
export matched City104 byte for byte. The historical IDA name at 036B5FCD
remains for continuity. See the [corrected comments](slottable-names.tsv).

B889 resolved on all 145 diagnosed draws after removing the incorrect vertex
requirement. No new or increased misses. B628 selected the same child as
CS124, with no owner at its sampled record. Missing inputs fell from
1,896 to 1,751 across 26 slots. No tiled pass receipt. A sampled present
at epoch 1212 preceded the watchdog at 08BD3A40.

## City113 unsigned indexed views

City111 selected exact keyed records for B493 and B494. In the tiled
pixel shader, USER2+0xc40 (E6E82359) now requires R32_UINT and USER2+0xf40
(F6EA1860) requires R8_UINT. The sampled record must match the selected
child, and the two formats cannot substitute for one another. The change
is restricted to tiled reflection. Comparing the City112 and City113
mounted route files showed only these two component changes, 199 rows
each across 11,888 bindings. 41 of the 240 recipes remain unsupported.

The City112 to City113 binding delta proved both gains on the same 145
draws with no increased misses. The total fell from 1,751 to 1,461 across
24 slots. The pass still omitted 180 draws and issued no receipt. A sampled
present at epoch 1350 does not establish visible gameplay. Lighting recorded
through generation 452. The watchdog fault at 08BD3A40 recurred with
no concurrent site build or IDA maintenance. The 82-second screenshot
request produced no image. Check the wait and completion chain before
another run.
