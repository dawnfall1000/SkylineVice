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
