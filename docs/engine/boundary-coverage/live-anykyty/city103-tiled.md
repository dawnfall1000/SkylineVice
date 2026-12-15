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
