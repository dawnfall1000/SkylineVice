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
- [Regular frame admission and frame modes](#regular-frame-admission-and-frame-modes)
- [Effect registry and fixed-name effect lookups](#effect-registry-and-fixed-name-effect-lookups)
- [Descriptor pools and resource primitives](#descriptor-pools-and-resource-primitives)
- [Row-181 world callback and water](#row-181-world-callback-and-water)
- [Shadow depth copy](#shadow-depth-copy)
- [Shader program patterns on the menu path](#shader-program-patterns-on-the-menu-path)
- [Input and title audio](#input-and-title-audio)
- [First-boot flow and menu admission](#first-boot-flow-and-menu-admission)
- [UI draw path to the UI root](#ui-draw-path-to-the-ui-root)
- [Draw resource binding and pass slot tables](#draw-resource-binding-and-pass-slot-tables)
- [Row 180 G5 buffers, row 189 bank ring, and the alias camera](#row-180-g5-buffers-row-189-bank-ring-and-the-alias-camera)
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

## Regular frame admission and frame modes

`0x0113C930` calls `0x000B55E0`, which runs the regular post-admission work. Its enabled path requires both bytes `0x0C62B9EE` (written at `0x064D896D`) and `0x0C59FDE0` (written at `0x064D8421`) to equal 1. The path at `0x000B561C` clears both flags, copies a `0x44`-byte block into `0x0C59FE30` and continues at `0x000B83A8` when no emitters are registered. The menu emitter count read at `0x000B5631` is zero in the examined static samples; a nonzero count is not yet observed.

The regular attachment path has two modes. Mode 0 holds until the first row-252 drain. Every later regular frame runs in mode 1, which records a primary preclear and selects color and depth independently. The regular owner's retire path releases its records before the stock destructor runs.

## Effect registry and fixed-name effect lookups

`0x03948FC0` is the registered-effect lookup and `0x03948E30` the by-name wrapper. A miss formats a message at `0x039491F9` and traps with INT 41 at `0x039491FE`. Across the ELF, 174 callers pass a literal effect name, and all 174 names are present in the mounted full FXDB. A further 23 callers compute the name at runtime.

Name presence does not mean the effect loads. Of the 912 full-FXDB effects, 377 contain at least one pass (465 passes in total) whose stage uses a shader type outside the ordinary graphics and compute families. Most are voxelize stages or an extended compute type. `rope_standard` is ordinal 314 with 89 passes; pass 88 is its voxelize technique. The rope lookup is at `0x02C1E60B` (name string `0x09C5FCCB`), reached from the row-181 callback through `0x02C1E510 → 0x02C1E617`.

Five sites bypass the registry and read the effect table directly by fixed name, storing the result without a null check:

| Site | Effect |
| --- | --- |
| `0x041CCA1B` | `ShallowWaterSim`, inside water simulation init `0x041CC950`; `0x041CCA24` reads through the result |
| `0x041CD0C9` | `WaterSimMgr`, same function |
| `0x03C6338A` | `ShotTrajectory` |
| two sites | `trailmap` |

`0x06154860 → 0x02530310` later selects pass 44 of `ShallowWaterSim`, an ordinary graphics pass.

## Descriptor pools and resource primitives

`0x0011FFF0` pops the legacy descriptor pool. It reads a cursor/limit pair at `0x0E3BEC80` and returns a slot pointer. Its encoders are `0x025D1FC0` (buffer view) and `0x025D21D0` (index or raw view); both store the slot at view `+0x18`. The third direct caller is `0x0148C511`, the single `call 0x0011FFF0` inside `CreateRetailPointerSlotAuxRecord`, whose only direct parent is `0x014A2C8E` in `0x014A2AA0`. That path sizes its request with helpers `0x013666F0` and `0x01365FF0`, which the triangle acceleration-structure path `0x02C22A80 → 0x01364A80` also uses (inference: it allocates acceleration-structure backing, not an ordinary buffer view; the exact structure class is not established). An empty pool reaches a typed INT 41: `0x014CA5DB` in the slot-child path `0x014C9990`, and `0x01BCB387` (after the `0x01BCB385` UD2 that follows `call 0x08F68A00`) in the texture-view path.

| Primitive | Role and callers |
| --- | --- |
| `0x025D58D0` | Typed grid-root buffer constructor. Most callers pass a null source, kind 1 and prior 0 on first creation, then call `0x0135DB40`. `0x02F3FB60` (structured bank ring, 30 callers including `0x02992389`, `0x0386750F`, `0x025D373C`, `0x041D9EDE`, `0x0394FFAC`) reaches it through `0x0532612E`. |
| `0x025D3360` | Root/view triple helper with 22 callers. Its calls at `0x025D3426`, `0x025D3458` and `0x025D3483` return to `0x025D342B/345D/3488`. |
| `0x025D3676` | Water readback triple parent: three `0x100 × 4` roots, kind 2, flags `0x88`, mode 2, tag `0x2D/0`, seed exactly `0x400`. Consumers are ring rotation `0x02846300` (through `0x0133CA50`, a CPU copy from root `+0x18`, and raw-view binds) and teardown `0x06156C3D`. |
| `0x01BCBCD0` | Texture family entry. Its stock body calls `0x01BCADB0` at `0x01BCC10C` (return `0x01BCC111`), which pops the texture pool. `0x03006321` is a separate direct caller. |
| `0x0386A690`, `0x0386BC10` | Keyed render-target lookups. Key `0xD000C` belongs to ColorPicker; the planner returns are `0x0386B3D0` and `0x0386A67B` (ColorPicker site `0x0386B3CB`). |
| `0x02C1F370`, `0x014C9990` | Buffer-view and slot-child primitives selected by argument shape rather than by caller. |
| `0x02F3FB60` closure record | The shared bank-ring factory reads an 8-pointer closure record at `[rbp−0x90]` of its caller's frame. The lane constructor (`0x053260E0` or `0x05326140`) is selected by flags bit 7. Row 189 reaches it through the two shells `0x025D4A5D` and `0x0394FE90`; the only two callers of the wrapper `0x0394FF90` are those shells. Caller `0x0394FDEE` passes flags `0x108`, which reaches the legacy registry `0x01BCB3A0` through `0x014C9990`. |

## Row-181 world callback and water

The row-181 scheduler job uses callback `0x069A1160` with hash `0x2F4335A5`. Its static walk visits `0x064ADF50`, water `0x0650C910`, terrain `0x0643D700` (called at `0x0699D076`) and PED `0x05B98F70`. The call `0x0699CB89 → 0x0650C910` passes mode 2. Its continuation `0x0699CB8E` leads to silhouette, river, terrain, PED and CPU tables. The terrain per-frame path at `0x011F50A5` runs only when byte `0x0C373101` equals 1.

The row-181 vertex thunk at `0x02C19A2D` reads the vertex declaration from `0x02C17170`. Generated meshes use element `0x500`, engine format `0x0A` (RGBA16F) and stride 8. The authored mesh uses element `0x300`, R32G32B32F and stride 12. The index-root readers are `0x062FA395` and `0x062FA412` in job `0x0369E590 → 0x062F6D30`; the draw site is `0x062FCD80` and the vertex record reader is `0x0120E17A`.

The hair bank factory `0x040B98F0` has five keyed calls (`0x040B998D`, `0x040B9A21`, `0x040B9B12`, `0x040B9BA6`, `0x040B9BD7`). The mode-zero wrapper `0x040B9860` passes constant mode 0, and the branch at `0x040B9949` skips all five. Mode 1 enters from `0x0647E376` and `0x0647E963`.

Water setup runs in this order after the registry serves the water effects:

1. `0x0650CC2D` calls the water view bank, which returns 2 at `0x0650CC32`. `0x0650CF76` calls `0x062E5710`, which returns no value; the caller does not read RAX.
2. `0x041CC950` initializes `ShallowWaterSim` and `WaterSimMgr`.
3. Water shading init `0x041D9D40` looks up `water_shading_surface_detail` at `0x041D9DF9`. At `0x041D9F8E` it requests a 1×1 texture with engine format `0x1C` (RGBA8 UNORM), flags 8 and a four-byte CPU seed `0x00008080` through `0x01BCBCD0`. `water_micro_geom` is already served earlier, so the unchecked read at `0x041DA087` is safe.
4. `0x041DA05F` interns the render configuration for `water_shading_surface_detail`, which pairs VS 6805 with PS 6865.
5. The water grid clear `0x0386F6EE`, reached through `0x0386DCEF → 0x0386F249`, calls `memset([0x0BF68C60], 0, [0x0BF68BD8] × [0x0BF68BDC] × 4)`. `0x0BF68C60` is not a separate allocation. It is the CPU view pointer at `+0x10` of the first of ten water-grid tile cells at `0x0BF68C50 + k × 0x20`. `0x0386F520` creates each tile through `0x062C5FB0` (R32F for k 0–4, RG32F for k 5–9, edge `[0x0BF68BD8]`), derives the view as `[[cell]+8]+0x18` at `0x0386F5AC` and `0x0386F639`, and clears every view. `0x0386F260` copies the views into `0xE8`-byte sample records, which CPU sampler `0x01158EE0` reads row-major. The other stores to `0x0BF68C60` are static initializer `0x0648A51C` and teardowns `0x0651078F` and `0x0650C044`; the arm at `0x06511242` frees.

`0x06154860 → 0x0299A240` performs the water effect and render-configuration lookups and registration.

## Shadow depth copy

Row 180 calls `shadowZCM` at `0x0642E6F0` from `0x064D89A6`. The `shadowSmartBlit` readers are:

- `0x0642EE76`: blit configuration key, pass 0, VS 2596 / PS 2910.
- `0x06438931`: compute bind and dispatch, family-5 stage 1335 `CS_DepthCopy` (masked variant 1336). The job route is `0x0643888C → 0x0643898D`.
- `0x02ADF11B`: inline copy path that continues at `0x02ADF2A1`.

The graphics blit arm at `0x02ADF9FA` requires byte `0x0BE4993E == 0`, which retail never selects. `PS_copyDepth` (PS 2910) therefore does not run on the retail path.

## Shader program patterns on the menu path

The menu-path inventory links 4,005 passes to 3,625 unique stages through 6,432 links. 33 pass selections are exact. The rest are candidates. `deferred_tiled` contributes 27 stages.

The light-proxy draws at `0x062FCD80` use conservative variations 1, 5, 7 and 3, all paired with pixel shader 1-344 `ps_light_proxy_conservative`, which contains five per-lane loops. The `LaserLightShadowRaytracing` and `ComputeClosestDepth` passes (5-283/284) run only when manager `[0x0BED1BF8]` has nonzero `+0xAC` or `+0x9C` (gate at `0x062F8BB0`). Programs 5-285/286 are selected only when `sceKernelHasTrinityMode()` returns nonzero, published at `0x0851CA82`; the base tier selects variations 8 and 9. The 32 `*_bvh8` stages use MIMG opcode `0xE5` for BVH traversal.

Recurring compiler patterns in the retail stages:

- **Pixel kill.** `s_mov_b64 live, exec; s_wqm_b64 exec, exec`, then per-lane `v_cmp` and `s_andn2_b64 live, live, vcc`, an `s_cbranch_scc0` exit taken only when every lane is dead, and `s_wqm_b64 exec, live` to keep helper lanes for derivatives.
- **Wave-any skip.** `s_cbranch_vccz/vccnz` also follows per-lane `v_cmp` results (weathering programs), so a VCC branch is not wave-uniform by itself.
- **Waterfall.** `v_readfirstlane` heads and descriptor fetches indexed per invocation, often single-trip.
- **Scalar spills.** Descriptor words spilled into VGPR lanes with `v_writelane_b32` and reloaded with `v_readlane_b32` before image instructions (39 stages).
- **Sample select.** 206 stages ballot a per-lane test with `s_quadmask_b64`, shift it left by 12 and OR it into sampler dword 3 of an `image_sample_*_a`. Bits 12–27 of that dword are reserved in the plain sampler layout, and their effect on gfx1013 is unmeasured. In `PS_copyDepth` and water PS 6865 the test is SampleId bit 0 (`v_bfe_u32 vN, vN, 8, 1`).
- **LOD query.** All 54 `image_get_lod` sites in 27 weathering shaders feed the clamped LOD into an explicit sample on the same image and sampler.
- **Cube sampling.** Cube coordinates arrive in face space from `v_cubeid_f32`.
- **NGG.** 78 vertex stages with `VGT_SHADER_STAGES_EN` value `0x82030` build primitive connectivity through LDS and barriers; 73 read it from a table and 5 generate it (PNTri wrappers).

## Input and title audio

The engine pad poll calls `scePadReadState` at `0x084123FD`. Return site `0x08412402` validates the result: `[RBX+0x5B0]` holds the handle, `[RBP−0xA0]` the sample buttons and `[RBP−0x54]` the connected byte. Its entry is `0x084123B0` and its caller `0x0840F780`.

The menu music asset is `menu_music_om7_rev2.awc`: eight Opus stems at 48 kHz. On the examined startup path the Bink decoder opens a stinger only for metadata and closes it at `0x089E1854`. The real-open writer `0x089E06F0` does not run before the first menu-path frames, and the AJM instance has no decode work. The engine decision that starts the music cue is not yet identified. The menu music banks are three 8-stem banks; all 24 stems are standard Opus.

## First-boot flow and menu admission

This flow is mapped statically and has not yet been observed in a boot.

- **The save system is not the menu selector.** `0x06565930`, `0x06573070`, `0x0535AD90` and table `0x0C047B70` manage save slots (`SARC%04d`, 16 records of 200 bytes, stage id at `+8`). On a fresh install the stage id stays 1: `[0x0A6B8188]`, `[0x0A6B8184]`, `[0x0A5F236C]` and `[0x0A921E64]` are 1 in `.data`.
- **The selector is the game-mode session object `[0x0DCECDE8]`,** created by a startup scheduler row through `0x0555DEA0`. In game state 13, mode-8 init runs `0x03DAEDD0`, which requests `americas://Story000/startContent?MODE=Current&NEWGAME#Code` through `0x0555D4D0` when the save count `[0x0C31F5E8]` is 0, and the load path otherwise.
- That request moves session state `+0x7C` from 7 to 0. On the next frame the per-frame session update `0x0555E500` calls `0x0449BF50(1, 0)` at `0x0555ECBE`, the first run of init modes `0x10` and `0x20`. `0x0555D4D0` has an INT 41 assert at `0x0555D506` that session case 9 triggers; reaching state 9 is the original failure path.
- **Waits.** State 6 runs its own job inside the wait loop (`0x0449B9B0 → 0x06574F70/0x065751F0 →` handler `0x065901C0`). The state-13 wait at `0x0449AF32` needs the boot save enumeration `0x065901C0 → 0x06572760 → 0x0656D5B0`, answered by the save-data provider. The save no-space dialog callback uses mode 3 (not progress mode 5), and the title does not call Close on that path.
- `0x0449C820` returns immediately: no init entry is registered for mode 2, so `0x08C01D50(&0x0AD94C58, 2)` does nothing. `0x0449B3E2` is only the state 3→4 write.
- **Stage-3 handshake.** The `0x01848C99` branch depends on `[[0x0DCECDE8]+0x1B3]`, which is 0 after construction; the only static writer found clears it. If both gate bytes are 1, stock waits for the renderer's signal, publishes word 4 and restarts stage two.
- **`0x050DB320`** is CPU-only: it registers a task record `{0, 0x050DF3C0, 0}` and seeds a flat hash map at `0x0AEFB8B0` with 191 (name hash, id 8–699) pairs. Its indirect calls are the thread allocator's virtual slots. The handler `0x050DF3C0`, run by task-ring worker `0x089F5920`, posts continuations; `0x050DFC70` is CPU-only and `0x050DFB80` reaches `RolloverRendererCommandContext` statically in 9 hops (not proven to run on the menu path).

## UI draw path to the UI root

The UI root `0x01A1FFA0` is reached on every regular frame, independent of game state: `0x0113C130` at `0x0113D118 → 0x031B6BA0 → DrawOrderedUiRecordBanks → 0x051E23C0 → 0x018E48C0 → 0x018E4A50 → 0x00512B40`, then either `0x005126D0` or `0x00513D50`. Its only gates are `g_menuSlideshowActiveByte != 1` and records in the active ordered UI bank, published by `0x01751090`. The `0x0524F7B0` route never reaches the draw. Which ordered record is the main-menu movie is not identified; the names are hashed.

- `0x00513FC3`: the draw parent ends when `[RBX+0x258] == 0` (empty draw). Nonempty draws need the clip and transform context.
- `0x01A1BE06`: RawImage upload for first-use textures. `0x00AC3A23`: the stateful TXD branch; the menu TXD and its generation-owned readers are not established.
- `0x01A20E72` stores `ctx+0x121D0`. It may point at the vertex-declaration object built at `0x0135A322` (count `+0x54`, elements `+0x118`, read by flush `0x00129BB0`). Unverified.
- Scaleform vertex formats come from builder `0x005157A0`. Emulating `0x01A27FA0` gives descriptors `[0x204, 0x1204, 0x104]` for formats `0x1005`/`0x100E` and `[0x1204, 0x104]` for `0x40006`. Factor bytes: T0Weight8 at b, instance byte at b+2, FactorAlpha8 at b+3; colour code `0x251` maps to `0x214`; VS 106 scales by 1020.04.

## Draw resource binding and pass slot tables

- **User-data blocks** (from `RendererDrawIndexed` `0x0008DF30`). A slot key's dword is an 8-byte field index inside a per-stage block (block + 8 × field), not a user-data dword. The block pointer goes into user dword `pass[+0x50+stage]` of one user-data mirror at `ctx+0x1E6A8` that every hardware stage reads, so vertex and pixel stages see the same user dwords. SF_Solid VS 188 reads `USER[2][0x0]` and PS 187 reads `USER[2][0x8]`: fields 0 and 1 of the same block.
- `pass[+0x54]` receives the global descriptor-bank pointer `[0x0E3BF130]`. `pass[+0x58..+0x5B]` are inline pointer ranges. `pass[+0x56]` carries numeric values (written at `0x0009B5AA`), not pointers.
- **Pass slot tables.** The four tables at `pass+0x30..+0x48` are the effect's side records at `+0xCE8[row[0x18+s]]`. The linker `0x0851E830` passes them to `0x08514DC0`. `0x08515FC0` builds interpolant and primitive state, not slot tables.
  - Before linking, `0x085146B0` (`CookRetailFxdbSideRecordSlots`) cooks each side record once. Slot = `(0x0299ADE0(hash, class) >> 2) & 0x7FF`, where class is 0 for tables A/B, 1 for C/D and 3 for F. Dword = `& 0x3FF`. It then sets `+0x0E = 1`, so every linked table has `+0x0E == 1`.
  - `0x08514DC0` derives the user-dword layout bytes `pass+0x50..+0x5B` from each linked stage's effect-database metadata bytes 8–16. Compute stages carry the same 12 bytes at `stage+0xF0..+0xFB`.
  - The mounted effect database holds 912 effects, 24,457 graphics passes, 3,836 compute passes and 76,436 tables. Every table the passes use is well formed, and every layout fits the 16-dword user-data mirror.
  - A pass record at `ctx+0x121D8` points at the tables.
- **Context interface.** Of the vtable slots `+0x68`, `+0x90`, `+0x98` and `+0x168`, only `+0x90` and `+0x168` emit console commands; `+0x68` and `+0x98` are CPU-only. ShallowWaterSim's compute readback at `0x0284687C` calls `+0x90` and `+0x168` on its compute stage.
- Terrain raster: the draw expands `3N` rectangle vertices to `6N` triangle vertices. The BA20 copy at `0x0354D139` follows a compression write at `0x0354CEE6` on the same command buffer.

## Row 180 G5 buffers, row 189 bank ring, and the alias camera

- **Row 180 G5 loop** `0x064D8745–0x064D87C3`: each iteration calls `0x014C9990` twice (`0x064D876A`: `0x104 × 4` bytes, `0x064D87A3`: `0x100 × 0x10` bytes, flags `0x108`) and stores the results at `[0x0C59FDF8][i × 8]` and `[0x0C59FE00][i × 8]`. The bound is dword `[0x0C62B9E8]` (compare at `0x064D87BA`). The loop is skipped when `[0x0C62B9E8]` equals the zero register at `0x064D8724`. The bound's writer and its first-boot value are not established. A boot (`r54w1-cold1`) logged index 1,185 at both sites and was still counting.
- **Weathering reset join `0x0315DEDE`.** The live values there are `R14D = ((R14D >> EBX) >> 1) + 7` and `[RSP+0x60] = (R9D >> 1) + 7`. They do not depend on the stage compare.
- **Alias camera.** After the regular clear, `0x0113CCD9` activates the camera at `[0x0DCCA198]+0x10` whenever that global is set. It is filled at `0x0196055C` from the camera list, for an object with vptr `0x0A2EA158`. CPU helper `0x00136AE0` performs the activation; `0x0113D1EE` calls it in the same frame.
- **Key lookup `0x03C5E130`.** At `0x03C5E153`, `eax & 0x3FFFFF` was `0x71` on the one observed read, so the lookup hit; `0x3FFFFF` is the miss value.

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
