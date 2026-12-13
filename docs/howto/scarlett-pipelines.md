# Matching Scarlett pipelines to PS5 passes

Use the local Series X 1.0.2.1 executable (file SHA256 e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993, Vodka build ID b99f876b74d4a77f03af5f878223b27bd647b5c35a79d5decd9f716504239e93) with Vodka's Series S profile. The local Vodka commit 499008d on b419376 adds SV_PIPELINE_TRACE in pipeline.rs at hand_out. Set this variable to a fresh absolute TSV path, set LARP_CACHE_DIR and LARP_DATA_DIR outside the checkout and disable mods. The hook records the title key, builder flag, stage hashes and graphics state before host compilation. It writes no shader bytes. Keep the caches, traces and generated inventories local.

## Reproduce the join

Run in PowerShell with Python 3.12 and blake3 installed. The saved run lives in E:/SkylineVice-Scarlett. The first two commands build reusable metadata indexes. With those available, the final command rechecks every key and maps the whole run together. Use fresh output filenames because the scripts refuse to overwrite captures.

```powershell
$d = 'E:/SkylineVice-Scarlett'
$x = 'E:/GTA6.Xbox.v1.0.2.1-CYBERLEEK/shaders.rpf'
$c = "$d/cache/pipelines"
py -3.12 -B tools/census/scarlett_pipelines.py "$d/archive.tsv" --archive $x
py -3.12 -B tools/census/scarlett_passes.py F:/GTAVIPS5/shaders.rpf $x "$d/archive.tsv" "$d/all-passes.tsv"
py -3.12 -B tools/census/scarlett_pipelines.py "$d/archive.tsv" --trace "$d/live.tsv" --passes "$d/all-passes.tsv" --drawn "$c/drawn-pipelines.txt" --manifest "$c/blobs/warm-manifest-v1.bin" --cache "$c/created-shaders.bin" --compact --shader-list "$d/ps5-programs.tsv" --output "$d/ps5-pipelines.tsv"
```

Omit --compact to include full state text. Search live.tsv by key for the original description. Run py -3.12 -B tools/census/test_scarlett.py for fixture tests. For an independent check of the PS5 base catalog, set SKYLINEVICE_SHADERS_RPF and run cargo run --release --locked -p sv-effects --example pass_names. All 27,145 comparable base rows agreed on selected PS5 stage IDs.

## What the capture proves

Both SGD5 catalogs have separate stage IDs. These archive offsets apply to the supplied builds only. The base member starts at 9000h on Xbox and 40000h on PS5. The init member starts at 10287000h and E980000h respectively. The join uses the complete multiset of Xbox container hashes from each pipeline, then member, effect, technique and variation to find PS5 selectors. Pass numbers differ in 2,239 matched base rows. A match suggests which producer to examine. Verify arguments, shader semantics, state, resource formats and lifetime on PS5 before binding anything.

The two loading batches yielded 84,239 handouts and 83,549 distinct keys. Each key reproduced from the ordered stages and graphics state. Of 19,099 observed shader hashes, 19,044 matched archive names and three more had embedded clear labels. The remaining 52 are Vodka structure-builder programs. The archive scan found 26,503 records and 25,889 distinct hashes.

| Classification | Keys | Meaning |
| --- | ---: | --- |
| single_pass | 74,562 | One catalog candidate |
| shared_stages | 8,444 | Several passes agree on one PS5 stage set |
| ambiguous_stages | 471 | Keep all alternatives until the engine selects the pass |
| structure_builder | 52 | Vodka flags these as structure-builder operations |
| embedded_clear | 20 | 18 Clear and two ClearMulti4 variants outside the catalog |

All 24,805 mesh keys have candidates, including 459 with ambiguous stages. The 83,006 keys with a single stage set reduce to 11,886 distinct catalog-qualified sets. The fresh cache recorded 10,780 warm graphics entries and 17 draw keys before the run was closed during compilation. These are separate observations. Later gameplay and host compilation of the whole set remain unverified.

For standard_2lyr_pxm_interior/deferred_drawmeshlets variation zero, Xbox mesh 4883 and pixel 5414 correspond to PS5 2982 and 3339. Keys 800aaf2a7701b125f5902858842862b3 and 836f7de3ad914efe8176d3e7e115122a describe six color targets with DXGI format numbers 29, 28, 28, 28, 34, 28 and one sample. The descriptions differ only in stencil write mask FFh versus 4Fh. Neither key was in the draw or warm list. No title address was inferred from a shader ordinal.

## Working in handout order

The raw Vodka trace has no header. Its row order measures requests at hand_out, including repeats. First mesh request 53,215 is minimap/0. The next four distinct sets cover water, HD buildings and interior minimap passes. They precede UV-space requests. Compilation order supplies leads for parallel work. PS5 callbacks still determine live selection.

The capture contains 6,685 distinct mesh hashes, 9,887 ordered mesh stage combinations and 24,805 mesh keys. All mesh matches are in the base catalog. No mesh key was in the observed draw list. Excluding 459 ambiguous keys leaves 7,197 distinct PS5 stage sets across 24,346 keys.

Run from the root after a world batch. Use a fresh path for the ordered list. The mounted direct test tries every unambiguous mesh pair once in first-handout order, including ones missed by selector scans. Its failures may require model or proxy selection. Its success establishes lowering and interface checks only.

```powershell
$d = 'E:/SkylineVice-Scarlett'
$b = 'target/world68e'
py -3.12 -B tools/census/world_families.py $b target/ps5-kyty-world68d.log.err --scarlett "$d/ps5-pipelines.tsv"
$env:SKYLINEVICE_DIRECT_STAGES = "$b/ordered.txt"
py -3.12 -B tools/census/scarlett_arrival.py $b "$d/live.tsv" "$d/ps5-pipelines.tsv" --emit-stages $env:SKYLINEVICE_DIRECT_STAGES
$env:SV_DIRECT_CENSUS = "$b/direct.tsv"
$env:SKYLINEVICE_SHADERS_RPF = 'F:/GTAVIPS5/shaders.rpf'
$exe = (Get-Content "$b/artifacts.jsonl" | ForEach-Object { $_ | ConvertFrom-Json } | Where-Object { $_.executable -and $_.profile.test }).executable
& $exe --ignored mounted_direct_family --nocapture
py -3.12 -B tools/census/scarlett_arrival.py $b "$d/live.tsv" "$d/ps5-pipelines.tsv" --direct $env:SV_DIRECT_CENSUS
```

The model and proxy overlap counts require a matching stage set and at least one successful offline route. Different passes can still have different links, resource claims and state. A paired shader can correspond to many pipeline keys. The direct report is separate.

### Validate a shader family

For a focused list, set `SKYLINEVICE_DIRECT_STAGES` to a text file containing one stage set per line such as `0-1144,1-1134`. Set `SV_DIRECT_CENSUS` to a separate output file. Setting `SV_DIRECT_SPIRV_VAL` to the local spirv-val executable checks each translated stage against Vulkan 1.3 through stdin. The test collects errors across the list and fails if any translated pair fails validation. A pair that could not be translated still appears with its lowering failure. Count the actual lowered rows. This checks stage modules before the live binder relocates them.

### Trace a serialized material word

For a focused normal boot set `SKYLINEVICE_TRACE_DRAWABLE_WORD` to `500eb7f8=7a1885882ac9748a` or another aligned class-5 address and expected 64-bit value in hexadecimal. The streaming callback logs matches before stock placement. Match stream ID, order, region and translated address to the same boot's placement probes. A negative result does not establish absence from the archive. Only pinned stores passing through this callback are inspected. Keep the variable unset on ordinary runs.
