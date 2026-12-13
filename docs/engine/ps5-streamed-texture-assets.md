# Streamed world textures: native images, consumer lookup, placeholders

## World68 cube residency

The [interior material](boundary-coverage/world62.md#world68bg-vulkan-cache-and-interior-materials) needs two cube views. The world68e trace at 0133FEE0 shows initial sparse records and complete replacement allocations with the same number of dropped levels. Both use the resident dimensions selected by the engine. Original dimensions are 512 square, 6 faces, 10 levels and tile mode 5.

| Top levels dropped | BC1, fmt 48h | BC6H, fmt 5Fh |
| --- | ---: | ---: |
| 0 | 110000h | 210000h |
| 1 | 50000h | 90000h |
| 2 | 12000h | 30000h |
| 3 | 6000h | C000h |

The surface descriptor in RebuildRetailStreamedTextureView determines stride. At 01342938 the effective base is max(first mip, dropped levels). For kind 2 with base below 15 and bit 0x1000 clear in the word at backing+0x43, 013429B2 lowers the width, height and mip count and resets the descriptor base to zero. A 512 square cube at base three thus has six 64 square chains, read in order from the original address. On the host the upload goes to mip three of the original image, and the sampled view starts there. The branch with the flag set retains the full surface stride. Base 15 has no supported resident upload.

The initial records at 002EDEF3 still advertise 102000h or 204000h bytes. The engine can replace these at 002EE87E with a smaller complete allocation. The same descriptor rule applies to both. The tiler calculates the spans. Only the addressed mip spans are read, and partial uploads require all six faces of a level to be readable. See the [manual pseudo-C](boundary-coverage/world68g-stream.c) and [named sites](boundary-coverage/world68i-names.tsv). The table above is observed test data. Pixel orientation and colour still need a completed frame.

The following sections describe earlier runs.


> Historical upload coverage below describes the t7431 baseline. The resource-lifecycle
> follow-up is [gameplay-resource-interface.md](gameplay-resource-interface.md): coherent leased
> lookup, bounded suffix views, withdrawal of ordinary aliases, fresh image generations on
> content publication, and full-allocation D=0 3D uploads. Streamed cubes, D>0 volumes and
> format 0x0B remain unproved. New fixtures are compiled, not yet executed by integration/QA.

How a world texture gets from the title's streaming pages into a Vulkan image, how a draw finds
it, and what a draw gets when the texels cannot be served. Code: `crates/sv-prim/src/
startup_streamed_texture.rs` (hook body), `startup_prim_texfamily.rs` (registry, placeholder
images, lookup), `startup_reader_chokes.rs` (`owners::probe`, the identity resolver every
lowered draw and dispatch uses). State of 2026-12-10, boots `t7431a`, `t7431b`, `t7431c`.

There is no asset loader of our own and none is wanted. The title opens its archives, streams
drawables and texture dictionaries into its own allocator and builds its own records; the
native renderer takes each resource at the engine call where its inputs still carry engine
meaning. Meshes are not loaded by us at all (see the last section).

## Where a texture enters

`RebuildRetailStreamedTextureView` 0133FEE0 (backing, request) is called by the streaming path
(`ProcessRetailDeferredStreamingReleases` 002EDA50, `CreateRetailStreamingTextureBacking`
03004DA0) whenever the resident levels of a streamed texture change. The hook
`skylinevice_streamed_texture_view` reads the 0x80-byte backing record and the 32-byte request,
then lets stock continue. Nothing here refuses.

| Record field | Meaning |
|---|---|
| +8 u32, +12 u16 & 0xFFF | element count and element size; their product is the byte size of the stored chain. The element size is not a format property (1024 after a storage move, 8 or 16 on a fresh BC record). |
| +24 | data address in the streamed window |
| +40 | embedded sampled view record (backing + 0x60, vtable 0A398DE0); this is the record a sampled slot holds |
| +56 | 16-byte description: width, height, count, kind, engine format, tile mode, samples, levels |
| request +0x14 | D: top levels of the description that are not resident |

## What loads for real

Single-sample 2D and 2D-array textures (kind 1) in tile mode 5 or 9, in these engine formats:

| Engine format | Vulkan format | Note |
|---|---|---|
| 0x0A | R16G16B16A16_SFLOAT | |
| 0x18 | A2B10G10R10_UNORM_PACK32 | |
| 0x1C / 0x1D | R8G8B8A8_UNORM / _SRGB | |
| 0x22, 0x29, 0x31, 0x36, 0x38, 0x3D, 0x41 | R16G16_SFLOAT, R32_SFLOAT, R8G8_UNORM, R16_SFLOAT, R16_UNORM, R8_UNORM, R8_UNORM (alpha) | |
| 0x47 / 0x48 | BC1 UNORM / SRGB | |
| 0x4A, 0x4D / 0x4E | BC2, BC3 UNORM / SRGB | |
| 0x50, 0x53 | BC4, BC5 | |
| 0x57 | R8G8B8A8_UNORM, B and R exchanged | |
| 0x5B | R8G8B8A8_SRGB, B and R exchanged | new; from the base table row (0x82, 0xF2E), the sRGB twin of 0x57. Inference from the table, not a traced selector call. First upload seen: 1024x512, mode 9. |
| 0x5F | BC6H_UFLOAT | |
| 0x60 | BC6H_SFLOAT, alpha one | new; base table row (0xB4, 0x3AC), the signed twin of 0x5F. Same kind of inference. Seen as 256x256 in boot `t7431b`. |
| 0x62 / 0x63 | BC7 UNORM / SRGB | |

Only the resident levels (D and below it in size) are read, detiled through the shared TXD
planner and uploaded; the sampled view covers exactly the uploaded resident levels.

### Reduced chains (new)

Before this change every mode-5 texture whose record size was not the size of its whole chain
was published without texels (`startup TXD tiled footprint differs from original record`).
Cause: 03004DA0 moves data address, count, element size and totals (+8, +12, +24, +84, +88,
+92) of a freshly created smaller backing into the texture's record and releases the donor.
The record keeps the full description, so its bytes are one complete chain for the
description without its top `k` levels, `k <= D`.

`plan_resident` finds `k` by footprint: the whole chain first (`k = 0`), then `k = D`, then
every smaller `k`. Level `L` of the texture is level `L - k` of that layout. Several matching
`k` are accepted only when they place every resident level identically; otherwise the texture
is not guessed and gets the placeholder (a 4 KiB record fits both the 64x64 and the 32x32 BC1
chain, which differ).

Evidence: the nine records logged by boot `t1333i` each match exactly one `k` (test
`reduced_chains_of_boot_t1333i_resolve_to_one_skip_count`); boot `t7431a` logged 34 distinct
reduced-chain shapes, for example

```
512x512x1 fmt 0x48 mips 8 tile mode 5: 0xb000 bytes are the chain without the top 1 levels (dropped levels 3)
512x256x1 fmt 0x62 mips 7 tile mode 5: 0x4000 bytes are the chain without the top 2 levels (dropped levels 3)
```

and the `layout not served` lines are gone (9 distinct in `t1333i`, 0 in `t7431b`).

## What gets a placeholder

| Texture | Why | What it would take |
|---|---|---|
| Cubes (kind 2; 64x64 to 512x512, formats 0x48, 0x57, 0x5F, 0x62) | The planner strides whole per-face chains. With D = 3 only a prefix of the record is committed and the smallest level of face 1 is already unreadable (512x512x6 BC6H: chain + 0x56000), so the resident levels of all faces lie together at the front. Whole cube records are also rounded up to 64 KiB (0x102000 -> 0x110000). Cubes were admitted in boot `t7431a` and withdrawn. | Establish the cube chain order from the stock surface-size routine (`CalculateRetailSurfaceSpanAndAlignment`, called at 03004DA0 +0x15xx) and teach the planner; then accept the 64 KiB rounding for whole records. |
| Volumes (kind 3; 32x64x32 fmt 0x0A, 256x32x8 fmt 0x36) | Slab layout of a partially resident volume is not mapped; the level reader assumes array layers. | Volume spans in `level_spans`, a 3D native image (the image creation already supports it for the placeholder). |
| Format 0x0B (base 0x41; 128x4) | With the eight bytes per texel the shared format table gives it, the planner's footprint of the 128x4 record is not 0x1000 bytes: storage geometry not established. | The record's real byte size and the base-format row for 0x41. |
| A reduced chain with several possible `k` | See above. | The stream level of the record (the level field of the streaming entry in 03004DA0) instead of a footprint search. |
| A served texture with no resident uploaded level, or whose pages were released | Nothing to sample yet. | Nothing; the real image is used again as soon as a level is uploaded. |

The placeholder is a 16x16 magenta/black checkerboard (4-texel cells, RGBA8, one level), one
image per view shape: 2D (also viewed as a one-layer 2D array), cube (six faces) and 3D
(16 deep). Shapes with no placeholder (1D, multisampled, cube arrays) stay stock views.

Log lines:

```
SkylineVice placeholder texture ready: cube 16x16 magenta/black checkerboard
SkylineVice PLACEHOLDER: texture 0x1030578100 (fmt 0x48 kind 2 512x512x6 mips 10) not loaded: cube chain layout not established; using the cube checkerboard
```

The `PLACEHOLDER:` line is written once per texture, the first time a draw or dispatch is
given the checkerboard for it, up to 256 lines per run; after that textures are only counted
(`startup_prim_texfamily::placeholder_counts()` returns distinct textures, placeholder binds
and real binds). The reason a texture is unserved is logged once per format at 0133FEE0
(`streamed texture without a native image: ...; placeholder`).

## How a draw finds the texture

API (all in `sv_prim::startup_prim_texfamily`, keyed by engine object address; no handle of ours
reaches the title):

| Function | Use |
|---|---|
| `streamed_binding(image, record) -> Result<Option<StreamedBinding>>` | `record` is the embedded sampled view record a slot holds. Returns the view, format, subresource range and image lease of the real texture, or of the placeholder (`placeholder: true`). `None`: not a streamed view record. |
| `streamed_sampled_view(image, backing)` | The cached sampled view over the resident uploaded levels of a served backing. |
| `streamed_state(image, backing)` | Residency state (D, first uploaded level, valid). |
| `placeholder_checkerboard(edge, cell, slices)` | The placeholder texels. |
| `placeholder_counts()` | Counters, see above. |

Consumers do not call these directly. `startup_reader_chokes::resolve_binding(image, record)`
is the identity resolver behind the lowered draw, copy and dispatch owners (`bind_tables::
resolve`, `startup_reader_draws`); its owner probe now answers a
streamed view record with `NativeBinding::Image { owner: "streamed-texture" | "placeholder-
texture", role: Sampled, .. }`. Before this change nothing consumed `streamed_sampled_view`:
a sampled slot holding a streamed texture resolved to "stock console view", which refuses the
draw.

Caching and lifetime: one native image per backing record, reused across 0133FEE0 calls while
the description is unchanged; the view record registration and the image go when the backing
is released (`retire_backing`, the 002F2630 / 002F2490 retire cut). Placeholder images are
created at 0133FEE0 (never at bind time, which may sit inside a recording) and are released
with everything else by `retire_all` / `retire_device`.

## Verification

- Unit tests (GPU-free): `cargo test --release -p sv-prim --lib -- streamed placeholder`
  (17 tests: record decode, reduced chains, ambiguity, formats, registration lifecycle,
  checkerboard).
- GPU fixture under the validation layer: `VK_ADD_LAYER_PATH=D:\VulkanSDK\1.4.363.1\Bin cargo
  test --release -p sv-prim --lib --features fixture-support -- placeholder` creates the 2D,
  cube and 3D placeholder images, their 2D / 2D-array / cube / 3D views and a 64x64x6 BC7 cube
  with a cube view of levels 2..7; no validation message.
- Title boots with validation on (`t7431a`, `t7431b`, `t7431c`): landing screen, 450 intro
  frames, loading, then the in-world black frame with the spinner as before (window capture
  during `t7431a`); the reduced chains upload, the four placeholder views are created, and the
  only validation errors are the two known ones of the B2-B5 depth target
  (`docs/howto/vulkan-validation.md`). The boots end in the title's frame watchdog
  (`RunRetailFrameEndHeartbeatWatchdog` 0847C190) as before this change. In `t7431b` the
  fault address is 06E37930 instead of 0847C55A: the watchdog calls the handler registered in
  `[0E0E75E0]` before its own null write, and `sub_E8FE70` (stage init modes 16/32) had its
  handler 06E37930 installed at that moment. Same stop, different last instruction.

Not verified: a textured draw. No world pass draws yet (51 render-job bodies are skipped as
unowned and G-buffer fill job 74 skips its draws), so no sampled slot named a streamed texture
in either boot: zero `PLACEHOLDER:` lines, zero real streamed binds. The lookup is covered by
the registration tests and the image side by the GPU fixture; the first boot whose world
passes draw exercises the join.

## Meshes

There is no mesh loader and no placeholder mesh. Geometry reaches the renderer as engine draw
records: model items and deferred operations of range 67, G-buffer fill job 74 and the meshlet
dispatch (`crates/skylinevice-arena-host/src/prim/native_geometry`). Vertex and index data are
the title's own buffers (native buffer owners, or CPU ranges uploaded at the draw); vertex
layouts come from the title's vertex declarations and the lowered title shaders. A draw whose
geometry buffer has no native owner is not replaced by a cube: there is no engine record that
would say where a cube belongs.

## Names queued for the canonical IDA batch

`docs/engine/ps5-streamed-texture-names-queue.tsv` (`va name kind comment`): the watchdog's
fatal-handler cell `0E0E75E0`, the null-write stub `06E37930`, `sub_E8FE70`, and a comment for
the storage move in `CreateRetailStreamingTextureBacking` 03004DA0. Not applied to the
database by this work.
