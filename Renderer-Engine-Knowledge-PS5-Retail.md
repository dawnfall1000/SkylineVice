# Renderer engine knowledge · PS5 retail

Executable addresses are PS5 ELF virtual addresses. Offsets written as `+0x…` are relative to the object or record named in the text. Archive offsets are identified separately. Names are analysis labels unless the executable or shader data supplies the name. Conditional paths describe the behavior selected by their original predicates.

## Contents

- [Startup, render heaps, and state](#startup-render-heaps-and-state)
- [Effect database, shader programs, and Wave64](#effect-database-shader-programs-and-wave64)
- [Command contexts, frame ordering, and output](#command-contexts-frame-ordering-and-output)
- [Scene attachments, clears, and transient placement](#scene-attachments-clears-and-transient-placement)
- [Post-processing and display resources](#post-processing-and-display-resources)
- [Geometry, deferred rendering, and compute](#geometry-deferred-rendering-and-compute)
- [Ray tracing, shadows, and indirect lighting](#ray-tracing-shadows-and-indirect-lighting)
- [Text, UI, and movies](#text-ui-and-movies)
- [Mounted data and texture streaming](#mounted-data-and-texture-streaming)
- [Temporal reconstruction and output sizing](#temporal-reconstruction-and-output-sizing)
- [Detailed engine reference tables](#detailed-engine-reference-tables)

## Startup, render heaps, and state

The engine enters at `0x04366790`. The renderer worker enters setup through `0x06F64C37 → 0x084E4C80`. The call at `0x084E4C8D` passes the owner at `+0x30` to graphics initializer `0x085434B0`, which copies a `0x1DA`-byte configuration and calls the device initializer at `0x0854399C → 0x08517CA0`. The worker completion and the initial-thread application callback have separate owners. Initial resource setup runs before application setting callbacks and the frame-begin helper at `0x0318C899`.

The earlier initializer loop at `0x62` reaches the startup CPU arena owner `0x0655AFE0`. It reserves 20 MiB at `0xFA00000000` aligned to 64 KiB, builds free-list buckets, registers the allocator, and publishes backing and allocator at `0x0C05C1E8` and `0x0C05C1F0`. `0x06568339` publishes the allocator to the thread record. `0x0854361A → 0x03E0FC20` initializes a separate renderer pool. The pool constructor publishes page bookkeeping before the transient planner selects and maps pages.

The device initializer constructs a worker context at `0x03B2A590` (`0x49100` bytes, `0x100` alignment), configures it at `0x03B2A820`, and stores it in guest TLS `−0x28` at `0x0851BF03`. The context keeps command cursors, semaphore, pool ID and pending logical state. The aggregate backing starts at `0x0E3BED90`. It contains a command ring followed by two independently 64 KiB-rounded arenas. The ring length is published at `0x0E3BEDA8`. The aggregate descriptor index is stored at `0x0E3BF140`, copied to `0x0E384188`, and later consumed by separate compute paths that supply their own offsets and lengths.

At `0x08544375` the AMPR initializer configures a buddy allocator over a 24.359375 GiB virtual span and gives 6.08984375 GiB of physical capacity to AMM. Duplicate initialization traps when `0x0E546058` is populated. Reservation, mapping, writes and release occur later at the resource owners. The APR bank and its CPU startup slab are separate from this renderer allocation stage.

The default-state sequence interns depth-only and stencil descriptions, raster, color masks and blend keys, and a sampler. The calls run under recursive lock `0x0E392A20` and write the returned IDs outside it. A discarded return can still acquire a cache entry. The 36-byte sampler key is published at `0x0E392A58`. The color loop produces all 256 masks across eight attachment slots, where a set bit enables RGBA writes for that slot. An additional alpha-only request uses write mask 8 for all slots. Twelve enabled-blend requests follow the sampler. The selected attachment formats and stages enter later render-configuration construction.

After default state the camera-slot owner stores its camera, transformation, projection and trailing records. Activation publishes the selected camera to TLS and returns the previous camera. The slot owner and camera viewport are independent of attachment extent, display mode and the physical output. The startup settings callback applies its four listener updates before frame recording.

## Effect database, shader programs, and Wave64

The effect database (FXDB) keeps distinct mode-zero owners for embedded and mounted-init catalogs. The full mode-one load at `0x0654D2A0` uses the selected mounted member's length and file buffer. Stage ordinals are local to the load's six pointer arrays. Effects resolve through those arrays at `0x0854926F`. The loader discards the temporary arrays and clears each family's pending mapped-source pointer after installation. The init member contains 22 mounted effects. The full member contains 912 effects with disjoint hashes and 500 common rows. The full member's family counts are `[7024, 7113, 10, 0, 0, 3184]` when the extended-stage gate is off. That gate skips 62 extended compute records referenced by 75 pass selectors.

The classed semantic resolver at `0x0299ADE0` searches the selected primary table then its alias table. Zero means no semantic. A technique lookup can use `FF` as its missing selector. The full merge starts from the init registry, reuses numeric IDs, preserves the first rich owner and applies the original alias and minimum/flag rules. The registry visits full common declarations, activated compute extensions and per-effect primary and optional secondary declarations. Technique words can encode first pass in bits 15–23. The 24-byte remap row supplies different stage-family ordinals. Side rows carry additional binding selectors and state override bits. Declaration membership, a resolved pass index and the referenced shader stages are separate properties.

The retail shader archive contains 18,272 visible records across 7,528 names and 17,549 payload digests. Source prefixes and encoded stage types are distinct. Compute `dispatch_modifier` bit 15 selects Wave32. Pixel `SPI_PS_IN_CONTROL` bit 15 selects Wave32. `VGT_SHADER_STAGES_EN` bit 22 is clear in the geometry headers. There are 43 compute workgroup shapes. The largest group by record count is 32×1×1 with 1,756 records. Twenty-three records declare 1,024×1×1.

| AGC type | Records | Wave32 | Wave64 | Width unresolved |
| --- | ---: | ---: | ---: | ---: |
| Cs | 3,222 | 2,072 | 1,150 | 0 |
| Ps | 7,678 | 1,001 | 6,677 | 0 |
| Gs | 7,337 | 0 | 7,337 | 0 |
| GsFront | 21 | 0 | 21 | 0 |
| GsBack | 10 | 0 | 10 | 0 |
| Fs | 4 | 0 | 0 | 4 |

The ordinary and Meshlets `vfx_triangleClip:CS_CollectTriangles` programs both declare a 1,024×1×1 workgroup and Wave64, yielding 16 logical waves. Both use `s_and_saveexec_b64`, `s_bcnt1_i32_b64`, `v_mbcnt_hi_u32_b32` and `v_mbcnt_lo_u32_b32`. The instructions explicitly use 64-bit active masks and both halves of the lane-count operation. The ordinary wrapped payload starts at archive offset `0x0DBD1560`, length 5,776 bytes. The Meshlets payload starts at `0x0DBD2F3A`, length 6,960 bytes.

## Command contexts, frame ordering, and output

The frame ingress `0x0318C899` retains the original outer timing owner. The inner helper takes the worker start tick, prepares scheduler and per-context state, updates the owner tick, checks its cookie and returns its success byte. The worker's AL gate precedes primary-output preparation at `0x06F64C5D`. Compute queue and late-copy branches have independent predicates. A cold queue can run the empty bookkeeping path without producing compute or copy commands.

The frame-binding helper uses an active context index and thirteen dirty phases. Dirty masks for fifteen indices are based at `0x0C036A00`. For an ordinary semantic ID, `id >> 2` selects the pointer/length slot and `id & 3` selects the dirty lane. Context pointer and length arrays are at `+0x40` and `+0x6200`. The alternate class-3 route uses arrays at `+0x5540` and `+0x7080` with its distinct dirty mask. A missing semantic skips the payload publication and still consumes the original per-index dirty phase. The dirty phase does not imply a write to every resource on its route.

The rotating roots at `0x0C036980/88/90` have two children each, sized `0x800/0x140/0x21C`. The middle root is initialized from a 320-byte zero source. The other two have later CPU writers, including `0x0131FD30`. The serial at `0x0E7C53BC`, or through the pointer at `0x0E7C53C8` when the TLS selector is active, selects the child by parity. Binding order is `0248 → 0x0C036980`, `0250 → 0x0C036990`, `024C → 0x0C036988`. A binding uses the child view and marks the GPU context dirty. The map/write path owns the later payload contents and publication.

The primary path binds the selected output and prepares the attachment before it changes the active camera at `0x06F64D78`. The worker applies depth, stencil, raster, color and sample defaults, activates and refreshes a temporary camera, and restores the original active camera. It continues through the timing and output-owner path at `0x06F65253`. Slot selection, command-buffer rollover, scheduler work and output presentation are distinct. The post-present worker continuation is `0x06F65258`.

The rendering timer uses independent renderer and worker start ticks and a calibrated binary32 scale in milliseconds per TSC tick. The worker end filter uses the new interval directly if `abs(old − new) > 1.0`, otherwise `fma(new, 1/64, old × 63/64)` with the stock intermediate rounding. In the absent-pair branch, GPU result slots `+0x38/+0x3C` receive positive zero. The end helper publishes an elapsed sample into a four-entry ring and advances before reading the next smoothing sample. The configured `33,333 µs` pacing path is derived separately from these timer values.

The regular scheduler publishes callback record `{0x0113C130, 0, 0, 0x0113C110}` at `0x053081DE`. Four mode-zero worker records start at `0x0E6B6530`, each of stride `0x40`. `+0x08/+0x10` holds request and idle event flags. `+0x28` holds the primary context. `+0x30` holds the optional companion, whose constructor allocates `0x48C00` bytes aligned to `0x400`. The companion retains its own allocator ID plus its companion slot from the separate bitmap at `0x0E3CF378`. The record ordinal, primary allocator ID and companion ID each follow their own allocation rule.

The compute batch at `0x01319F00` uses two 12-byte indirect dispatch triplets at offsets `0/0x20` in a TLS-selected argument block. `0x063EEB00` writes X from counter differences and sets Y/Z to one. The block holds three aggregate-relative offsets at `+0x60/+0x64/+0x68`. The input streams include 24-byte and four-byte strides. `0x08535A00` issues the selected argument offset, and the producer uses the shared aggregate base and ring slot references for retirement. The independent job at `0x024A0420` assembles per-item compute records with separate source and binding ownership.

## Scene attachments, clears, and transient placement

The logical image recipe is 14 bytes and includes dimensions, layers, format, layout request, sample/mip fields and options. Usage and logical clear values arrive as separate factory inputs. An attachment, sampled view and writable view can refer to the same image, with distinct format interpretation or subresource. The startup primary output and optional secondary output are distinct from the 1×1 auxiliary color/depth pair. The auxiliary pair has a separate multisample construction path. Primary and companion readers retain independent view selectors even when they refer to one backing.

Conditional clear materialization can expand compressed clear state through `Agc::Toolkit::cs_dcc_cleartopixel_frags_c`. A separate graphics fallback uses `Agc::Toolkit::vex_clear_vv` with the selected attachment recipe. The graphics clear owner registers one shared vertex stage and eleven pixel combinations. The final fast-clear technique row has its own role. The engine's conditional-clear boundary is `0x01989580`. The selected coverage, sample mask, routing, packed format and write mask determine whether the operation clears the entire image or preserves some prior components or samples.

Default textures retain the original initialized CPU spans and format routing. The two sampled default groups are separated by an attachment pair. `0x01BC4D9C` resolves seven reusable sampled-view references in source order `[20,0,1,2,4,14,11]`. The default-tail `im` block selects mipmap passes `57/58` and semantic IDs `0481/0485/003D` and registers five vertex recipes. The subsequent early immediate initializer selects techniques `90/91` with passes `91/92`. Main-thread prewarm publishes six sampler recipes and two nine-lookup format sequences.

The scene initializer is reached from `0x0449C3D3` and returns at `0x04239E94`. `0x04236D03` creates one RGBA16F scene-color backing with distinct attachment and writable storage views. The owner creates separate integer and floating-point textures, depth views and multi-mip chains. It publishes six CPU-authored 32-byte dimension, reciprocal and dispatch records, and a separate 28,800-word storage buffer. The regular output handoff at `0x05307AC0` creates independent RGBA8 and D32 attachments at `0x05307B86` and `0x05307ECE`. Camera viewport, scene render extent, regular offscreen extent and display extent are independently selected.

The secondary tinted-shadow MRT at `0x04237561` uses engine format `0x56`, usage `0xA8` and white logical clear. The title table maps it to AGC format/routing `0x86/0xF2E`, linear A1R5G5B5. B, G and R occupy successive five-bit groups from the least significant bit, and alpha is bit 15. The white clear packs to `0xFFFF`. A null primary result skips companion construction in the original branch. The enabled raster recipe uses ONE/ZERO blend coefficients and an RGB write mask, preserving the existing alpha bit. Sampled and writable binding use different class/hash keys. The traced compute shader has four-component image stores whose active descriptor still needs identification.

The transient planner registers type `0x0981` resources with a backing ID, node ordinal and inclusive first/last passes. `0x040D44A8–0x040D4508` sets the backing-to-node and node-to-backing relationship. Planner `0x08530C20` tracks virtual span separately from physical peak overlap. At a shared endpoint it counts new allocations before releasing the previous last-use rows. The physical node and final view lists have separate slabs. The physical node stride is `0x30` and the final view node stride is `0x28`. The pass intervals describe planning lifetimes. Identifying a GPU writer or reader requires the selected pass and binding.

| Transient family | Engine ownership and consumers |
| --- | --- |
| IDs `01–09`, passes `B2–B5` | `0x0532D630` builds fixed and dynamic targets with separate color, depth and sampled identities. Particle readers use paired D32 views and distinct BGRA outputs. Dynamic query substitution selects the separate `0x0CD4E250` primary and leaves ID `07` independently owned. |
| IDs `0C–12`, passes `A9–AA` | Seven packed-float images from `0x040C3AA0`, two full-size and five downsampled levels. `0x03857754` calls the first identified bank consumer. |
| Nested display branches | Distinct full-size, one-eighth-size, packed mip, uint and aliased views. The selected TLS and capability branch determines the factories, cleanup path and reuse eligibility. |

## Post-processing and display resources

The post-effects startup sequence selects ACES, LocalExposure, TAA2 and `taa_utilities`, trail recipes, a luminance pyramid, EntityMask, display and temporal history banks, blur/DOF, and footage. The parent keeps the TAA2 listener branch, exposure scalar at `0x064B178C`, callback sweep at `0x064B19DB`, listener dispatch at `0x064B1A2A`, then the cookie and return. The listener and resource setup obtain CPU configurations whose selected draws and dispatches have independent attachment and shader bindings.

The nested display bank enters `0x03864D90` and uses renderer dimensions, TLS identity and capability. Its eight-level packed chain at `0x03868F2D` has individual mip attachment, sampled and writable views plus a whole-chain sampled view. The independent one-mip packed image has its own interval. The R32_UINT image from `0x0386B9E1` publishes distinct sampled and writable aliases over the same backing. The full-size packed and one-eighth-size BGRA roots have ranges `A3–B9` and `89–99`. Other roots include fixed RGBA targets, structured display-grid records and two independent 32-byte float4 buffers. The latter have a separate additional view over the first backing.

The luminance path at `0x03868CA8 → 0x01BC5CB0` derives original scaled and rounded extents for up to five RGBA32F levels. Each level keeps sampled and storage views. When both sequencer control bytes are zero, `0x029936B0` produces 5×1 and 1×1 luminance sources. `0x03868CC6` prepares four independently backed copy destinations from those sources. The transfer at `0x0384D2B3` names the source and companion. `0x0383C781` selects the companion for result readback. The source, transfer destination and readback use are distinct. The SDR `postfx_lut` context holds a 33³ RGBA16F volume with a separate writable alias.

`EntityMask` declaration 61 selects `ApplyFog` technique 12, first pass 18. The cached state at `0x0394AD0E` combines mounted stages with RGBA8/RG8/D32 compatibility. The three-vertex draw at `0x03841E80` supplies the actual attachments. The mode-two weathering producer at `0x064D2CD0` builds 34 vertices of stride 8 and type `0x10` with format/routing `0x47/0xFAC`. The corresponding draw at `0x011DBE5E` uses primitive 5 and vertex count 34.

The `decoration_blend` owner contains five atlas-update banks and a copy bank. `0x0113C964` enters the update under the original byte lock. Nonempty update records carry dependency, channel mask, source views and subresource selections. The terminal copy branch assembles resource ranges and calls `0x0026A900` at `0x02BB7B4E`. The owner also has ten color mip chains, five depth groups and ten HiZ families, with separate state recipes. `DistantObjects` effect 51 has seven techniques and eight passes. Horizon draw and cull use selectors 5 and 6. The title publishes its singleton at `0x02997372` with readers beyond the LOD job.

## Geometry, deferred rendering, and compute

Default geometry initializer `0x02C1F840` builds three structured sources, R16 templates of 96, 168 and 192 indices, and 36 generated R16 grids. Grid generation keeps the six-by-six selector order and emits six indices per quad with the original winding and base offsets. The generated index consumer reads the selected slot at `0x08D3AACA` and calls the indexed draw at `0x08D3AD52`. The separately authored geometry below uses the same unsigned 16-bit index width with a different vertex layout.

Scheduler callback `0x064E8D00` enters `0x064D2A90` on the mode-two path. The row owns a six-class geometry arena, an initialized `0x240`-byte structured fallback, authored mesh factories and a later deferred graph. Archive-copy producer `0x06996370` reserves 48-byte instance records in the class-three second bank under a capacity check. The freelist at `0x0653BD90` uses 24 fixed key/stride pairs, stock counts and caps, and terminates each list with `0x1FFFF`. The archive, buffer, freelist and graph each have independent retirement rules.

`0x064D3CB5 → 0x02C22F40` invokes the four geometry builders in order. All use primitive 4 and layout 2, which selects 24-byte vertices and a separate `UINT16` index stream. `0x02C1EA40` retains a `0x90`-byte CPU shell, publishes primitive/layout/index count at `+0x08/+0x09/+0x0A`, and stores both stream wrappers. The independent index and vertex upload calls are `0x02C1EB5D` and `0x02C1EB1A` respectively. Teardown destroys the index wrapper first, then the vertex wrapper and CPU shell.

| Builder | Vertices × stride | Indices × stride | Root ELF VA | Indexed consumers |
| --- | ---: | ---: | --- | --- |
| `0x02C235B0` | 256 × 24 | 1,440 × 2 | `0x0BF00F28` | `0x01986BF4`, `0x036B8675` |
| `0x02C22F80` | 24 × 24 | 36 × 2 | `0x0BF00F30` | `0x036B82F5` |
| `0x02C231F0` | 32 × 24 | 180 × 2 | `0x0BF00F38` | `0x036B8751` |
| `0x02C23C40` | 130 × 24 | 768 × 2 | `0x0BF00F40` | `0x036B8569` |

The deferred parent call at `0x064D3CBA` enters tiled effect setup, two CPU record arrays, two completion labels, nine deferred declarations and a separate target bank, then G-buffer fill. `deferred_tiled` is effect 44, selectors `00/01`. Array roots `0x0B3EFB60/70` each have capacity at `+0`, live count at `+4`, and CPU pointer at `+8`. Growth to 8,000 records × 16 bytes retains the live prefix and frees the previous allocation. The later upload reads the selected count at `0x062FA0DA` and copies the exact prefix at `0x062FA1E4`.

The two completion recipes at `0x0B3EFAD8/E0` are `D20393F2` (kind 1, policy 2) and `252FA538` (kind 2, policy 1). The stock helper allocates a `0x58`-byte shell, claims a 32-byte completion-pool entry and clears its first qword. The completion pointer lives at shell `+0x50`. A later deferred callback can read the address at `0x011F32E2` before command emission at `0x011F3307`. Scope exit and cookie on the declaration path precede the target-bank factory calls.

The G-buffer fill declaration at `0x0299DD60` selects technique hash `0x5488CC10` and writes seven u16 semantic IDs beginning at `0x0B3EF9B0`. The selector is at `0x0A90E14C`. CPU recipe builder `0x062F6A70` reads the stock ownership root `0x0B3EDCD8` and accesses its technique map at `+0xC68`. The two configurations have separate outputs at `0x0B3EDCE0/E8`. Their inputs include the selected pass, vertex layout, blend, depth/stencil, raster, color/depth format tags and primitive. Root readers include `0x01205DA3` and `0x01207609`.

The mode-two buffer group enters `0x0252BD20` from `0x064D3CC4`. Structured roots, inline typed texel views and explicit full-range aliases have separate publication sites. Example ranges include `0x180 × 8` structured, `0x401 × 4` R16G16_UINT and two independent `12 × 4` R32_UINT buffers. Only the `0252C326` branch of the seven later roots copies an original 52-byte zero payload. The remaining buffers take their own writer paths. The original alias teardown precedes release of its aliased root.

The resource family starting at `0x063EF5E0` includes a `1,024 × 24` record table, eight rotating two-child banks and small typed/structured fallback operands. Table construction, CPU reserve, record append, frame upload and retirement have independent producer sites. `0x03235B67` transfers exactly `24 * live_count` bytes. The view binds under semantic 1536. The null-input one-texel R32_UINT fallback is semantic 2413. The `0x50`-byte binning constants payload stores descriptor indices at `+0x38/+0x3C` and scalar bits at `+0x40` under semantic 321. The rotated bank lane is selected by title epoch parity from the relevant TLS source.

The meshlet effect preparation paths through `0x02993FB4/0x02994009` own nine buffer/view roles. Visibility selector `FF` skips its resource arm. Texture-compression family-5 stages 2697–2701 are BC1, BC1 fast, BC3, BC5 and BC7 in that order. `alphaResolve` has 11 techniques, 13 passes and 34 semantic queries. Its compute depth-tile and dilation command sites are `0x0307468C` and `0x03074A13`. Its separate CPU configuration builder at `0x02525260` acquires depth resolve, velocity-depth resolve and underwater-prefilter configurations into `0x0BF03578/80/88`.

The mirror target producer uses the aspect-ratio mode from settings `+0x550` and width/height from `+0x608/+0x60C`. `0x064AE09B–0x064AE126` clamps a selector to `0..3`, scales the two axes by `0.50/0.75/0.33/0.66`, truncates and rounds each up to a multiple of 32 with minimum 32. The factory group includes packed float, RGBA8, D16 and uint outputs. `0x064AE921` uses one-sixteenth extent and `0x064AEABA` uses half extent.

## Ray tracing, shadows, and indirect lighting

The PSR registration loop at `0x0851C98C` reads 515 relocation-backed 24-byte records at `0x09F11370`, containing ID, AGC header and code pointer. Parallel strings use `0x09EC73C0`. All 515 headers mark compute programs. There are 496 distinct payload hashes. Names cover Morton build, BVH handling and utilities. The reader at `0x08538761` selects a catalog object before an indirect dispatch at `0x0853886F`; its enclosing producer records additional dispatches. Catalog registration establishes program identity. Scene and geometry provenance must follow the actual selected dispatch.

The PS5 quad constructor at `0x063EF440` creates four float3 vertices and six R16 indices. The caller constructs an eight-vertex, 36-index box at `0x02C22960` first. The quad publishes the stream objects at owner `+0x68/+0x70` and calls triangle geometry row writer `0x02C22A80`. The writer reads those fields and produces a row containing stream pointers, counts, stride and format. The unit geometry path establishes input layout for that row writer.

Capability byte `0x0E7C2180` selects `shadowmask` or `shadowmask_bvh8` and also selects paired probe, diffuse and SR effect declarations. The scene calls at `0x064D5B79/7E/83` initialize the probe, diffuse and SR owners in that order. Denoising has its own effect declaration. Resource factories copy exact source ranges into separately owned buffers. Later frame uploads and teardown use independent sites. The active classification branch can bind the packed tinted-shadow image as MRT slot 1 or a sampled/writable view, depending on feature gates and its selected pass.

## Text, UI, and movies

The embedded text owner at `0x0394CE80` selects `draw_tex` and `draw_sdf` with shared `TextVSQuad` and separate pixel stages. The font parser uses metrics scale 1024×512 and a 256×128 R8 atlas. Atlas producer `0x032FEF30` consumes `0x8000` title-authored bytes before the font publishes its technique choice. Glyph UVs normalize against the metric scale. The linear-repeat and point-repeat sampler prewarms are separate from the sampler selected by a draw.

The cold `im` aggregate `0x02522500 → 0x02C20180` builds seven `float2` records, 56 initialized bytes preceded by a `0x60`-byte fetch prefix. The recipe is one dword `0x00000800`. `0x0197B406` binds the aggregate and the logical offset/stride tuple. `0x0197B4CE → 0x0006E830` later records an auto-index draw. The immediate owner has separate pass-selection, state and semantic publications.

The mode-15 prepass at `0x0113D107` selects mounted technique 38, variation 0, pass `0x26`, VS family 0 ordinal 4 and PS family 1 ordinal 33. Rect-list input has three 24-byte vertices, each composed of float3 position, packed RGBA8 and float2 UV. The selected fragment program consumes RGBA from the 96-byte constant block at `+0x20`, multiplies by interpolated color, and exports FP16 round-toward-zero. The shader pair uses no texture or sampler. The original coverage is an axis-aligned rectangle with the selected viewport, scissor and sample mask. The next output-state call at `0x0113D113` installs the default white view under semantic `0x0465` before the UI traversal at `0x0113D118`. The attachment restore and terminal composition at `0x0113D213` follow the traversal.

The movie controller called from `0x031B6E75` resolves a movie definition from the request at controller `+0xB0` and publishes its instance at `+0xC0`. `0x02635DC1–0x02635DEB` follows the definition through `+0x60 → +0x18 → +0x40` to a data object, clears tags from the string pointer at `+0x48` and uses the basename in its `MovieView` label. The definition and instance state have separate identities. The ordered path promotes a retained capture at `0x018E4B2F → 0x004F9600`. The prepare loop at `0x00513D50` checks its mesh cache before dispatching to `0x02FE2440` on a miss.

`0x02FE2440` writes converted vertices and rebased R16 indices. It preserves stock mesh order and advances by the original recipe strides. Counts and byte offsets belong to the cache entry and its distinct vertex/index backings. The draw producer at `0x01A1FFA0` checks the renderer flags, primitive and batch cache before consuming those spans with fill, viewport, transform and target state. For kind-5 `SF_TexTG`, `fill+0x20` holds the texture wrapper and `fill+0x18` the sampler-control word. Two bytes in that word determine the six-slot sampler index `((low8 + 3*high8) mod 256) mod 6`. Fresh texture uploads and existing backing reuse have separate producer paths.

The Bink owner uses mounted `rage_bink` ordinal 3 with four CPU pass views, and `bink_script_utils` ordinal 4 with thirteen script recipe keys. Decoded-plane and source-pitch selection happen on the later frame path before drawing. The regular `postfx_footage` owner independently retains two depth recipes, five sampler recipes and a zero-initialized R32_UINT texel view. The consumer's actual frame, texture and selected stage determine the draw.

The mode-two map callbacks publish `uiMap`, `minimap` and `minimap_interior` (ordinals 827, 127 and 128), 26 semantics, 19 selected map techniques and 117 graphics configurations. The title selects TXD `0x3A4D4` through its mounted lookup. Fog-of-war has two separate resource banks and 18 configurations. The `qr_code` init effect links VS0/PS78, two 3,920-byte data buffers and two 896×896 targets. An anonymous target and its texture key enter the procedural dictionary, separate from the mounted TXD. `BlurFilters` effect ordinal 10 owns 49 technique/pass rows and the warmup retains 288 CPU graphics configurations.

## Mounted data and texture streaming

The APR app bank is created at `0x06F65748`, before the first scratch-slab request at `0x06542BCC`. It reserves operation credits and byte budgets, then accepts mounted read and backing-change operations. `0x08AE8EE1/0x08AE8EE8` assign the lane serial. The submit path at `0x0219A9C9` queues admitted lanes and `0x0219AA56` retires the oldest while releasing its byte charge. In the alternate bank, allocation generation and numeric slot identity are distinct. Stage-seven rows join the wait list through `0x08AE1BA3`, snapshot the submitted serial at `0x08AE1BC9` and test retirement before the promotion at `0x08AE118B`. Scratch release can use the logical length, distinct from padded allocation extent.

Mounted shader reads resolve the actual member and app device. `0x01CA5AD0` clamps the logical range before calling `0x02D483E0` and updates the stream cursor after completion. The raw backing path at `0x02D484A8` passes the app device, resolved file object, physical offset, destination and clamped length. The positional reader `0x083FA4A0` reads the file ID and bounds against its length. Mode-zero init uses a `0x1A433C`-byte member. Mode-one full load uses a `0x0E900DBF`-byte member. The retained effects and stage source references have a lifetime separate from the temporary startup scratch slab.

TxdStore request metadata and texture staging are separate regions. The `0x3A508` resource uses a `0x4C00`-byte CPU span and a `0xBA0000`-byte class-6 texture span. Its first texture record has dimensions 17×17×17, RGBA16F, tile mode 5, one mip and selected view 2. Source size `0x1B000` accounts for 27 4-KiB tiles. Stock relocation runs at `0x08BFA4F0` and `0x08BFA63F`. Geometry preparation at `0x00AC41E4` resolves the staged source. View creation uses the engine format, routing and actual source slice. The texture slot receives the resulting view token at `0x00AC4290`.

The `0x3A509/0x3A50F` pair contains 135 textures with flags `0x8` and view selector 2 across 18 engine format/routing combinations. The `0x3A50F` height field is 1536×1748, single mip and layer, R16 UNORM with `(R,0,0,1)` sampling. The `0x3A512` packed 10:10:10:2 pair contains two 32³ one-mip volumes of `0x20000` bytes each. Alpha-only routing places the single stored channel in sampled alpha. The BC3 path transfers 16 bytes per 4×4 block and preserves UNORM versus sRGB interpretation.

The mounted layout has separate levels, navigation, textures, BVH4/BVH8 and map-shard package families. Examined RPF9 member headers occur at variable offsets. Level and navigation extents require 64-bit physical offsets. Mounted lookup, physical I/O completion, decode/layout conversion, publication and first use are independent operations. A package name or a compression string alone gives no codec identity for a selected member.

## Temporal reconstruction and output sizing

The frame producer `0x03837D00` builds the engine record and calls the active object's `+0x68` method at `0x0384295B`. Mode 5 selects PSML object `0x0B3D2B70`; method `0x062E6C60` assembles views and appends reconstruction commands on the admitted hardware route. The alternate caller at `0x03842920` can return targets instead. Mode 6 selects `0x0B3D2DB0` and `0x062EAE60`. The examined non-Trinity branch selects mode 6. Equal size pairs select `TAA2` and unequal pairs select `TAA2U`. The selected mode-six dispatch at `0x062EBA61` rounds X and Y up in units of eight.

Scene D32 depth view `0x0BF1A428` reaches input `+0x08`. RG16F motion attachment `0x0D6FABE0` reaches `+0x28` and has a same-backing sampled view at `0x0BF031A0`. `taa_utilities` binds both at `0x03839DEB/0x03839F0E` and records compute at `0x0383A412`. A separate geometry path binds motion as color slot 7. A single-motion-attachment branch records a three-vertex draw at `0x0120C39D`. These bindings establish independent depth and motion roles, with motion units and jitter conventions still unresolved.

PSML selects RGBA16F output owner `+0x150` via `+0x88` when populated, otherwise `+0x58`. The returned record group comes from `+0x58/+0x70`. On an unequal-size branch, the subsequent draw binds `+0x70/+0x88` at `0x062E765D` and records at `0x062E7883`. The conditional draw and returned-record provenance follow separate paths when the third backing is selected. Camera, attachment and output extents remain separate throughout reconstruction.

## Detailed engine reference tables

### Fixed-function state

| State family | Retail CPU key and startup sequence | Consumer evidence |
| --- | --- | --- |
| Depth and stencil | 24 bytes, eight depth-only requests and four stencil-enabled requests through `0x02F34470`. | Selectors include `0x0198A16A` and `0x022EDD43`. `0x0E392A4E` comes from `0x08543DD0` and encodes test/write enabled, always compare, stencil off. |
| Raster | 16 bytes, five requests through `0x02F35760`. Three publish u8 keys. | `0x0252D371–0x0252D37D` reads the selected recipe in configuration setup. |
| Color and blend | 68 bytes through `0x0135D4B0`. The 256-mask loop sets full RGBA or zero per attachment slot. One alpha-only prewarm and twelve enabled-blend requests follow, with the sampler between them. | `0x022EDFC5` reads the indexed color table. A discarded interner return can still acquire a cache entry. |
| Sampler | 36 bytes, `0x085440CC → 0x0394CFE0`, publishes at `0x0E392A58`. | Text setup prewarms linear-repeat and point-repeat recipes. The actual texture or text binding selects a sampler. |
| Frame semantic misses | Bits 8, 12 and 5 resolve init-catalog keys `0/8E78E380`, `0/6F5BF8AB`, `3/A6D779F9` to zero. | Original per-index dirty-bit clears still execute. Previously bound values remain in place. |

### Selected scene backing and view producers

| Producer ELF VA | Resource contract and publication |
| --- | --- |
| `0x04237A44/0x04237B24/0x04237BFE/0x04237CE5` | RG32F, R8 UNORM, RG32 UINT and R32 UINT color targets with separate writable companions. |
| `0x042381AC` | Six 32-byte dimension records from `0x0BF035F0` become the 192-byte uniform range at `0x0BF03558`. |
| `0x042383BD/0x042384A0/0x042385FF` | Independent D32 attachments. `0x042385FF` leads to scene depth at `0x0BF1A428`. |
| `0x04238767` | Two-level R32F image with distinct writable mip views at `0x0BF1A440/48`. |
| `0x04238A8A` | 28,800-word buffer, `0x1C200` bytes, with separate whole-range view at `0x0BF1A468`. |
| `0x04238FE2` | Sampled depth and three depth attachment aliases of the reconstruction backing. |

### Deferred startup declarations

| Lookup ELF VA | Root ELF VA | Mounted effect | Ordinal | Techniques / passes |
| --- | --- | --- | ---: | ---: |
| `0x03949AF9` | `0x0B3EF9D0` | `deferred_lighting` | 42 | 12 / 19 |
| `0x03949B0E` | `0x0B3EF9D8` | `deferred_volume` | 46 | 1 / 4 |
| `0x03949B23` | `0x0B3EF9E0` | `tiled_lighting` | 785 | 3 / 13 |
| `0x03949B38` | `0x0B3EF9E8` | `tiled_lighting_standard` | 787 | 2 / 60 |
| `0x03949B4D` | `0x0B3EF9F0` | `tiled_lighting_wetness` | 790 | 2 / 60 |
| `0x03949B62` | `0x0B3EF9F8` | `tiled_lighting_underwater` | 788 | 2 / 60 |
| `0x03949B77` | `0x0B3EFA00` | `tiled_lighting_global_glints` | 786 | 2 / 60 |
| `0x03949B9E` | `0x0B3EFA08` | `shadowmask` or `shadowmask_bvh8` | 322 or 323 | 1 / 32 |
| `0x03949BB3` | `0x0B3EFA10` | `height_buffer_offset` | 110 | 1 / 1 |

| G-buffer semantic class | Hashes in publication order |
| --- | --- |
| 1 | `CD298441`, `FAE2DFB3`, `08A77B3C`, `FAFBDFE1`, `08607AAA` |
| 0 | `D3B06C7D`, `CEA74024` |

### Indirect lighting and binning

| CPU owner call | Mounted selector source | Resource size and lifetime evidence |
| --- | --- | --- |
| `0x064D5B79 → 0x02998320` | `indirect_light_probes` 115/116, selector 0 `C7CC7DAF` | 35×16 at `0x0B3F2D08`, update `0x0315D438`, retire `0x0630E985`. Adjacent 28×128 at `0x0B3F2D50`, view `0x00928FFC`, retire `0x0630E9B3`. |
| `0x064D5B7E → 0x062FE5C0` | `indirect_diffuse_lighting` 113/114, selectors 1/0 `5541FF88`, `04A973A7` | 34×16 at `0x0B3F0440`, update `0x06304DEC`, retire `0x06301DF5`. |
| `0x064D5B83 → 0x06325480` | `sr_tracing` 753/754 and `sr_denoising` 755, selectors 0/0 `7E204E39`, `147FE5A7` | 52×16 at `0x0B3F4668`, update `0x0632D282`, retire `0x063296D5`. |
| `0x063EF72D` | Table binding, class 0 hash `11934694`, ID 1536 | 1,024×24 at `0x0BDB05B0`. Upload `0x03235B67`, view binds `0x00925736/0x009258BC`, retire `0x04179D88`. |
| `0x06414376`, `0x06414507/45` | Class 0 hash `0C0C53C3`, ID 2413, and class 3 hash `3806A41F`, ID 321 | R32_UINT fallback and independent one-element ranges of 4 and 16 bytes. |

`ShaderBinningUtils` technique `9ADA5704` maps family-5 stages 1386–1390 to `CS_ClearShaderBins`, `CS_GenerateShaderBinOffsets`, `CS_ClearShaderBinCoordCounts`, `CS_GenerateShaderBins` and `CS_GenerateShaderBins_Tiled` in that order. The same semantics can be selected in other mounted effects, so the active shader and descriptor writer determine access type and direction.

### Texture format and routing

| Engine / AGC / route | Storage interpretation | Sample or write rule |
| --- | --- | --- |
| `0A / 47 / FAC` | RGBA16F | RGBA. |
| `18 / 32 / FAC` | 10:10:10:2 UNORM | R is the low ten bits and A the high two. |
| `1A / 24` | Packed R11G11B10 float | Single packed backing for mip, sampled and attachment views when selected. |
| `1C / 38 / FAC`, `1D / 82 / FAC` | RGBA8 UNORM / sRGB | RGBA with the selected numerical interpretation. |
| `22 / 1D / 22C` | RG16F | `(R,G,0,1)` for the sampled route. |
| `29 / 16 / 204` | R32F | `(R,0,0,1)`. |
| `31 / 0E / 22C` | RG8 UNORM | `(R,G,0,1)`. |
| `36 / 0D / 204` | R16F | `(R,0,0,1)`. |
| `38 / 07 / 204` | R16 UNORM | `(R,0,0,1)`. |
| `3D / 01 / 204`, `41 / 01 / 800` | R8 UNORM | Red route `(R,0,0,1)` or alpha route `(0,0,0,R)`. |
| `47 / A9 / FAC`, `48 / AA / FAC` | BC1 RGBA UNORM / sRGB | 8 bytes per 4×4 block. |
| `4A / AB / FAC` | BC2 UNORM | 16 bytes per 4×4 block. |
| `4D / AD / FAC`, `4E / AE / FAC` | BC3 UNORM / sRGB | 16 bytes per 4×4 block. |
| `50 / AF / 204` | BC4 UNORM | `(R,0,0,1)`. |
| `53 / B1 / 22C` | BC5 UNORM | `(R,G,0,1)`. |
| `56 / 86 / F2E` | Linear A1R5G5B5 | RGB-only raster writes preserve alpha. |
| `57 / 38 / F2E` | RGBA8 backing | Sampled channel order B,G,R,A. |
| `5F / B3 / 3AC` | BC6H UFLOAT | `(R,G,B,1)`. |
| `62 / B5 / FAC`, `63 / B6 / FAC` | BC7 UNORM / sRGB | RGBA with the selected numerical interpretation. |
