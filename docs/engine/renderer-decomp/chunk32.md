# Chunk 32 — PSR BLAS recording

Eight SDK-layer functions: classic ACB node stages, DCB build selector, paired DCB/ACB compact copies, paired Trinity initializers, and paired Trinity node-stage recorders. `08F638F0` retains its census module `grcore.context`; its body is the ACB PSR counterpart of `08F5DA20`, not an engine-context owner.

## Engine cut

- `RecordRendererAccelerationStructureBuilds@063F4480` is the shared engine scheduler. ELF callsites `063F5873` and `063F58CC` call slot `+2E8`, `063F5894` calls finalize `+2F8`, and separate branch `063F55BD` calls compact `+2F0`. The latter reads wrapper +28 and argument pointers +20/+48/+18 from the active batch object (hex offsets). The frame coordinator `032325E0` calls the scheduler at `03235DA5`/`0323677C` (rmap). This is a static path, not evidence that either receiver was selected at runtime.
- Stock RELA: compute vptr `0A3DC2C8`, slots `0A3DC5B0/5B8` → `0286E8C0/024635B0`; graphics vptr `0A3DC5E8`, slots `0A3DC8D0/8D8` → `08553540/085535E0`. Both wrappers load the renderer context from wrapper +8; ACB/DCB bases are context `+121B0/+12610` respectively. Use targets and wrapper offsets, not the swapped class prefixes in some old decomp comments.
- `BuildRetailBlasConfigurationAndCompaction@01366FC0` appends 16-byte work records to `g_rtPendingBuildList@0BDB0580` (capacity/count/backing pointer at +0/+4/+8). Verified callers include `UpdateRetailRtSceneInstances@063F6350`, `RegisterRetailRtGeometrySet@064060F0`, and four more geometry setup/queue functions. `WriteRetailTriangleGeometryBuildRow@02C22A80` is a title-side triangle source lead; `063F5E90/063F60E0` are geometry-source/backing prep helpers called by the scheduler. Do not assume one producer contract covers every geometry family.

## Console-side structure

- Classic and Trinity node bodies consume prepared 120-byte tagged rows. Trinity reads work row count at work state +56; work state byte +10 masked by the phase argument changes shader catalog variants. Tag 2 reads per-row work count +52 and shader pointer +56. Catalog IDs 142/145, 148/152, 156/163, 159/166 correspond to triangle/no-fan and refittable variants; IDs 170/171 are Trinity AABB. Catalog pointer table at `0E7C2190`; shader object +32 points to SH register entries and byte +92 gives count. Classic ACB ID 141 is the classic AABB kernel. Trinity begins with kernel ID 1 after scratch/control WriteData packets.
- Compact wrappers construct 32-byte rows (four qwords). Both paths dispatch catalog 345 (header) directly and 349 (body) indirectly after an event/acquire. ACB uses dereferenced row +8 plus 256; DCB programs an indirect-argument base/offset. No reason to reproduce these formats on PC.
- `cutcensus.tsv` shows 21 patched AGC callsites in 3 ACB bodies. These are command/sync interceptions, not proof of title BLAS ownership. No matching producer patch found at `063F4480`.

## Native work and limits

- Reuse `crates/sv-rt/src/startup_rt_scene.rs` for Vulkan build/update/compacted-size/COMPACT copy. Missing integration is the title adapter at the engine batch boundary: geometry and backing handles, build/refit vs compact intent, completion/publication and retirement. Do not lower AGC scratch words or run the SDK packet writers on PC. Preserve CPU preparation and queue decisions that do not require console formats.
- Largest unknown: exact producer-record field meanings and lifetime/ownership across the two engine build groups and compact branch; static slot targets alone do not establish active queues or resulting publication. No title execution performed.
