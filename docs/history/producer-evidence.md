# Scarlett producer evidence, Series 1.0.2.1

The startup quad supplies a complete static chain from engine-owned vertex and index data to a named Xbox BVH import. The generated index stream and TriangleCollection pass 0 also have identifiable producers and consumers. I found no runnable integration in the supplied paths connecting these title producers to the SkylineVice Vulkan/SDL3 host. The game was never launched.

## What identifies this build

- `G:/GTA6-Dump/MicrosoftGame.Config:6–9` names version 1.0.2.1 and the Scarlett executable. REA identified `game_scarlett_master.exe` as AMD64 PE32+, 120,181,760 bytes, SHA-256 `e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`. All title RVAs below use preferred image base `0x140000000`. Shader byte offsets and DLL addresses have their own address spaces.
- SDK line numbers below refer to `_SDK/Xbox-DEV-2026-10-Microsoft-GDKX-10.0.26100.9661/Extracted/2026.10-GDKX-ExtractedforBuildSystems/Microsoft GDK/261000/xbox/include/gen9/d3d12_xs.h`. The header identifies operations and data layouts. It does not establish which SDK build the title linked.

| REA evidence | Observation on the supplied files |
|---|---|
| `ev_3fb473f814a0daa445cdaa85b2d510d3e0b47c6e48f94212ec2351c68e0d11aa` | `inspect_pe_imports` on the game. Complete standard-table coverage, 68 DLL descriptors, 587 function imports, no declared delay imports. The XboxBvhBuilder entries include prebuild info at IAT RVA `0x6793f98` and batched build at `0x6793f88`. |
| `ev_bb6fd8ee305a179181d949aec8469aadb992a9ac951224af9d429c1b59dd250e` | `inspect_native_exports` on `G:/GTA6-Dump/XboxBvhBuilder.dll`, SHA-256 `99f803ac22c01ef329dddb1d40be67238d2a812d01e8d040b3cb5135bc23707e`. Exact decorated names match prebuild info at ordinal 7, preferred DLL VA `0x180021880`, and batched build at ordinal 4, VA `0x1800216a0`. |
| `ev_88a6b4e1751dfa6c1f70fa2960e899fb34f1589cd45e57aad6ef464bacd5255e` | REA/Rizin decoded title call and jump instructions for the BVH chain, collector dispatch and index producer. The prebuild and batched-build instructions resolve to the two named IAT locations. |
| `ev_7853b7be497d02bd7f0a6efc453efcbcf44edd69e17e6df24c14c62bdb7c5822` | REA/Rizin decoded the startup quad constructor, read its two constant ranges and verified the quad-to-row-builder call. It also read the index loop increment/bound, the collector batch store at `0x54bed92` and the second collector caller. |
| `ev_7e4b468f366e944e8a36dcbf00564111f54e1d879a138f52c318917d91102390` | REA/Rizin inspected the VA returned by the Rust SDK index. It read `ff 90 78 01 00 00` at `0x1400328b8`, the producer's 192-byte extent and 96-element count, and the engine object's store at `0x140117001`. |

All three Rizin calls completed, with the same before/after title digest. Rizin reported skipping large regions during its automatic string search. These findings use instructions, bytes and PE tables. They make no negative inference from that string search. No existing REA analysis or snapshots were opened or edited.

## DXR — unit quad and scene instances

1. **Engine input.** Constructor RVA `0x325d620` takes the first 48 bytes at `0x63dd350` as four 12-byte positions and the first 12 bytes at `0x63dd3b0` as six little-endian R16 indices. REA read positions `(-1,0,-1), (1,0,-1), (1,0,1), (-1,0,1)` and indices `0,1,2,2,3,0`. The constructor passes the streams to factories at `0x325d6b9` and `0x325d6e6`, stores the two returned objects at owner offsets `+0x70/+0x78`, and calls the 48-byte geometry-row writer `0x5c0c3b0` at `0x325d6f2`. The row exposes the two addresses, position/index formats, stride and counts. See `_decomp/rs-dxr-present-9b4d8174/out/dis_5c0c3b0.txt:7–38` and `Renderer-Engine-Knowledge-Series-1.0.2.1.md:108`.
2. **SDK anchor.** Row writer callsite `0x5c0c45d` calls `0x4ee1860`, which jumps to `0x75480`. Inside that initializer, the call at `0x7595c` resolves through IAT `0x6793f98` to `XboxBvhBuilder::GetRaytracingAccelerationStructurePrebuildInfo`. This joins a named external method to the upstream producer through actual instructions. The separate build phase drains queued owners at `0x3260db0`. The graphics arm dispatches at `0x3261b0a` via engine slot `+0x2e0` and reaches `0x2490110`. Its full-batch call at `0x24902ac` reaches IAT `0x6793f88`. The SDK defines the batched descriptor at lines 25243–25249 and the corresponding command-list signature at 27680–27683. The DLL method's receiver is the builder. The graphics command list is an argument. See `_decomp/rs-dxr-present-9b4d8174/out/callers.tsv:14,93,99`, `_decomp/xbox-dx-call-inventory/import-references.tsv:5,17` and `_decomp/xbox-dx-call-inventory/producer-maps/dxr-present/producers.tsv:11,15`.
3. **Scene handoff and consumer.** The 96-byte instance row written by `0x4e93bd0` carries a transform, ID/mask, contribution/selector flags and a BLAS owner-derived address. Scene processing at `0x16ef290` selects rows and the drain builds TLAS data from BLAS destinations. These CPU scene/geometry records are the point where a native renderer can select its own Vulkan resources. The unit case does not establish traversal shader bindings, all instance flags, or whole-scene retirement. The archived state-object site `0x24813ef` identifies pipeline creation only. Its dispatch consumer remains unresolved. See `Renderer-Engine-Knowledge-Series-1.0.2.1.md:104–112` and `_decomp/xbox-dx-call-inventory/producer-maps/dxr-present/producers.tsv:6–7,18,27`.

## Memory — generated R16 index stream

Producer `0x15ebff0` writes 96 R16 indices for 16 quads to the stack. Its three 32-byte stores at `0x15ec134, 0x15ec175, 0x15ec17e` repeat with a 96-byte increment to 192 bytes. At `0x15ec4d9` the factory receives the live source, 96 elements, 192 bytes and no external backing. It allocates and copies before publication at `0x15ec4e5`. The engine still owns both the generation rule and the source at the pre-factory point. See `_decomp/rs-memory-dbc124ea4075/15ebff0.asm:55–69,209–220` and `_decomp/xbox-dx-call-inventory/producer-maps/memory/producers.tsv:105`.

The selected wrapper enters context field `+0x12638` at `0x117001`. The dirty flush reads it at `0x32830`. Its SDK arm binds a view at `0x328b8` via list slot 47, byte offset `0x178` (header line 18823, `_decomp/xbox-dx-call-inventory/sdk-vtable-slots.tsv:2623`). The alternative inline arm emits the view at `0x32880`. The draw path at `0x117164` consumes the selected view when its issue gate passes. Title release and global clear occur at `0x4add147/0x4add153`. Safe reuse on PC requires completion of the actual submitted GPU reader. These locations do not identify a live last-use fence. See `Renderer-Engine-Knowledge-Series-1.0.2.1.md:74` and `_decomp/xbox-dx-call-inventory/producer-maps/memory/producers.tsv:111–112`.

## Wave32 — TriangleCollection pass 0

Engine function `0x54be170` creates the 52-byte batch records. The group is published at `0x54bebca`, with batch stores starting at `0x54bed92`. The two callsites at `0x3367bb4` and `0x3367e25` pass address, count and pass to `0x3367f40`. It binds the batch span and calls the graphics-context dispatch helper at `0x336819f`, with groups `(1,1,count)`. The SDK anchor is graphics command-list slot 14, offset `0x70` (header line 18637, `_decomp/xbox-dx-call-inventory/sdk-vtable-slots.tsv:2590`). The archived receiver trace locates the list at context `+0x127c8`. The fallback tail-jumps through a register at `0x56b3f`. An alternate branch writes an inline packet. See `_decomp/xbox-dx-call-inventory/producer-maps/compute/producers.tsv:361` and `Renderer-Engine-Knowledge-Series-1.0.2.1.md:82,86–90`.

The effect inventory identifies ordinary collector pass 0 as `b02ccb011c3610a6` and meshlet pass 1 as `6e07418822ec24ce`. The pass-0 disassembly identifies `shaders.rpf@0xf66d55b`, a 1,024 × 1 × 1 workgroup, low/high mask rank instructions, a 64-bit population count and an LDS atomic reservation. These are static Wave64 operations. Header lines 18361–18366 define the independent Xbox compute PSO Wave32 flag. No Wave32 title execution was observed. Decal/trail consumers reach an indexed indirect argument through `0x39db135/0x1420275`. Full classification, allocator relocation and inter-frame synchronization matter to a live replacement. See `_decomp/rs-compute-dd45578b/tc/effects.txt:50608–50609`, `_decomp/rs-compute-dd45578b/tc/collect.disasm.txt:1–2,2791–2802` and `Renderer-Engine-Knowledge-Series-1.0.2.1.md:90`.

## What the PC host exercises

| Path | Observable fixture contract in source | Live join still required |
|---|---|---|
| Generated indices | `src/index_buffer.rs`, `record_upload` and `verify`, generates the 192 bytes, records a native update and transfer-to-index dependency, binds the index buffer and checks copied bytes. | Title generation → native allocation → actual indexed draw and last-reader retirement. |
| Wave32 compute | `shaders/collector.comp:6–8,39–55` starts after classification and successful reservation. It consumes a fixture bitmap, ranks kept triangles by subgroup ballot and produces packed indices. `src/collector.rs`, `Fixture::check` and `verify`, check output against synthetic batches, including counts crossing 32 and 1,024. | Engine-produced source ranges, classifier, shared heap allocation/relocation, argument publication and a title draw consuming the result. |
| Vulkan ray tracing | `src/ray.rs`, `unit_triangle_geometry` and `verify`, construct a row with synthetic addresses, use the quad constants above and verify two primitive hits plus geometric and mask misses. `shaders/ray.rgen:11–16` fixes the four rays. | An engine-owned row arriving at the PC resource resolver, scene instance publication, actual traversal and retirement. |
| SDL3 platform | `src/main.rs`, `main` and `verify_gpu`, open the host window, poll input, drive tones and present frames. The smoke branch calls the GPU fixtures where device capabilities permit. | Engine window, input, audio and frame owners invoking this host. |

These are source-level descriptions. This investigation ran no fixture or game process. Historical static maps and external build logs cannot attest a current end-to-end run.

## Replay an index lookup with Zword

Run the built Rust index CLI from the workspace root.

```powershell
crates/sdk-index/target/debug/scarlett-sdk-index.exe query evidence/scarlett-sdk.sqlite method IASetIndexBuffer
```

In the observed output the declaration is `D3D12GraphicsCommandList, IASetIndexBuffer, 0x178, d3d12_xs.h, 18823`. Graphics row 136 and memory row 110 both return `site_rva=0x328b8`, `site_va=0x1400328b8` and `producer_rva=0x32520`. Both byte guards report `matches PE`. Here the index's producer field names the state flush containing the call. Follow the selected object back to the data producer at `0x15ebff0`.

Use the Scarlett binary ID and the preferred **site_va**. Set `$exe` to your own copy of this build. The PS5 adapter is specific to the retail ELF.

```powershell
$exe='E:\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe'
$expected='e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993'
if ((Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ne $expected) { throw 'Wrong Scarlett image' }
$store="$HOME\zword\store"
$id=(& zword import --store $store $exe | ConvertFrom-Json).binary_id
if ($id -ne $expected) { throw 'Unexpected import' }
zword instructions-at --store $store $id 0x1400328b8 --count 2
```

The Zword 0.2.1 replay matched the six original bytes `ff 90 78 01 00 00` at `0x1400328b8`, a call through `[rax+0x178]`. To inspect the enclosing routine, run `zword decompile --store $store $id 0x140032520 --max-bytes 1400`. Verify the receiver and upstream object flow before assigning a method. For an RVA-only row, add the title base once. An IAT RVA identifies a pointer slot and a DLL export address belongs to the DLL image. SQLite supplies the lookup results. The table above preserves the original evidence IDs.

## Search boundary for integration

The executable inventory under `G:/GTA6-Dump` returned one EXE, the Scarlett title. Its standard imports include `d3d12_xs.dll` and `xg_xs.dll`. No desktop D3D, DXGI or Vulkan loader is declared. The earlier startup walk traces the single identified graphics initializer to Xbox device creation and records its coverage of dynamic loads and two inferred entry edges. See `_decomp/pc-reach/PC-STARTUP-REACHABILITY.md:13–33`. PE imports alone cannot decide dynamic reachability.

In `D:/SkylineVice` the Rust entry point owns a platform validation loop. The archival `_decomp/rage3/native/vihost.c:1–2,16–26` exposes a research harness for calling selected flat-image functions. The archived `_decomp/graphics-producers-b652f24c/row10469-draw-join/draw.cpp:1–14` is a desktop D3D12 exercise. Neither provides the three title-to-Vulkan producer joins above. The SDK tree contains development tools and samples. The search examined the manifest, title imports and startup report, host entry points and likely native research artifacts. It did not enumerate every member of every archive or test another build or machine.
