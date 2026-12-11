# Cascade argument and reveal brief — t_4528b905

Exclusive files: `native_lighting/cascade_record.rs`, `shadow_arguments.rs`,
`shadow_quads.rs`, their own tests. GPU sibling owns generic TiledPipeline/array
execution; do not make a competing shader backend. Use shared `interface.rs` and
publish exact prepare/record hooks to the integrator. No caster geometry owner,
RT module, native_post or installer edit belongs here.

## Reveal sampled-index source — closed by t_0847744c

Read `reveal-native-index.md` and `reveal-indices.tsv` before implementing reveal.
All18 stages use one independent index: BC56297B+218 represents the **C042D08
sampled primary**, native `SCENE_TARGETS[13]` R32_SFLOAT, not a native table ordinal.
Original main-view036A611F packs it beside independent BF1A438 at+21C;
036A6712 publishes544-byte constants. Initial constructor copies unwritten stack
bytes, not a zero/default image. The exact direct-binding adapter has162 pinned
same-width edits for44 descriptor fetches/528 samples. Numeric prefix/PPPC reads,
branches, samplers and both original outputs stay unchanged. Image writer CS280
and source publication/content/retirement are separate typed dependencies.
No runtime admission is implied: shadow owns the checked transform; downstream
parent owns the existing scene13 acquisition/unpublication seam.

## Allocation / alias / writer / indirect-read identity — closed

P:`02996430:54–107,108–114`, original ELF region in `evidence.json`:

| Owner field | Actual allocation / publication | Semantic / shader |
|---|---|---|
| `+0x10` | `CreateRetailTypedDisplayGridBuffer(200,4,...,usage144,...,fmt39,...)`, **800 bytes** | native storage + indirect-dispatch argument buffer |
| `+0x18` | raw writable alias of **+0x10**, not an independent allocation | owner word+0x6E, class1 hash`D539CE53`; classify `USER[0]+0x630` |
| `+0x20` | distinct list allocation, `ceil(tile_count/64)*256` elements at4-byte stride, source constructor97 | classification list, not dispatch XYZ |
| `+0x28` | raw writable alias of **+0x20** | owner word+0x6A, class1 hash`7BBDA276`; classify `USER[0]+0x620`, reveal `USER[2]+0x620` |
| `+0x30` | sampled alias of +0x20 | separate read-only binding; don't resolve it to +0x10 |
| `+0x38` | distinct 25×8-byte allocation | per-class counters/prefix state, not the argument buffer |
| `+0x50` | distinct `ceil(tile_count/1024)` ×100-byte allocation | intermediate classification storage, constructor81 |
| `+0x58/+0x60` | writable/sampled aliases of +0x50 | separate from argument/list/counter allocations |
| `+0x40/+0x48` | writable/sampled aliases of +0x38 | counters supplied to classify/copy/reveal as selected |

Binding identities are source facts, not guesses from equal extents:
P:`0092F9B0:340–359` binds owner+0x18 and+0x28 via their corresponding semantic
words; `semantic-routes.tsv` joins their raw side-table paths. Native owner
resolution must prove those aliases refer to the **same backing and publication**
as their allocation before any recording. Native buffer binds use offset0 or a
suballocation meeting actual device/storage/indirect alignment; original size800
is **not** evidence of a particular Vulkan memory-allocation alignment. Every
indirect offset must be4-byte aligned and bounded by the actual retained buffer.

### Exact argument contents and selected order

* Both unified-clear variations are mapped: raster **CS121**, RT **CS122**. Local
  size is16×16×1. In both, PC0x44 masks to global linear index `<25`; PC0x4C uses
  `index<<5`; PC0x64 resolves `USER0+0x630`; PC0x78 writes three dwords `(0,1,1)`.
  PC0x80 also writes zero to the matching25×8-byte counter rows through
  USER[2]+0x10. In the **argument allocation**, only `[32*i,32*i+12)` is initialized,
  `i=0..24`. No assertion that padding or
  all800 bytes were cleared. The RT sibling has additional storage outputs and
  cannot be replaced wholesale with raster clear.
* `cascadeshadows_tile_classify` variation4 is **CS127**, actual workgroup
  **25×1×1**. It reduces actual per-class counts, applies the source-selected
  scale, `ceil` then unsigned conversion, and writes **X only** at PC0x164,
  offset `32*class`, through the same `USER0+0x630`. Do not dispatch32 lanes or
  guess `ceil(count/64)`: its class-specific factors/constants are program input.
  PC0x14C is the argument descriptor load. Y/Z come from the earlier clear.
* `0643D350:98–170` reads owner+0x10 and calls indirect dispatch with byte offsets
  `32*i`, `i=0..17`. Last offset`0x220`; last read ends`0x22C`; the18-slot address
  span is`0x240`. The allocation holds25 slots because other class work uses the
  remaining namespace; do not shrink it to18×12 or18×32 bytes.
* The source-selected simple-clear/other classifier arms are not a license to
  mark arguments initialized. Carry provenance `ArgumentsInitialized` from the
  actual selected initialization + count writer in the same generation. A
  legacy-ready label or an old allocation address is not that provenance.

The native owner can encode the same clear/update with equivalent typed native
compute, but may not initialize XYZ from a ready flag or copy BE7EF20 into this
buffer. Full selected classification writes to counters/list/masks are also
required; argument dimensions alone do not compute the shadow result.

## BE7EF20 / BE846A0 → actual shader plane uses — closed

P:`0298FF80:108–155`: original scene-row records are processed by CPU helper
`029905F0`, resulting16-byte records copied to BE7EF20, capped1400; BE846A0 is
record_count/4. The reveal uploads **64×quad_count** bytes at stride16 via owner
word+0xA4 (P:`0643D350:84–95`), class0 hash`277A0A74` registered by constructor
`02996430:212`. The4-byte per-variation constant is `i+32*quad_count`, owner word
+0xA0, class3 hash`00AF7035`, not a descriptor or byte count.

Original selected stage evidence in `reveal-storage.tsv` distinguishes **real
load liveness** from declarations:

* CS137–145 / reveal variations0–8 **do not load the CPU quad buffer**. Do not
  invent a CPU payload dependency in those shader bindings merely because the
  wrapper uploads it. Their other list/argument/image inputs remain required.
* **CS146–154 / variations9–17 (PPPC)** load it at **`USER[4]+0x30`**. For CS146,
  PC0xE28 loads its V# into s28..31. Actual scalar-buffer float4 loads occur at
  PCs0xF64,0xF90,0xFBC,0xFE8 and repeated branch arms0x106C..0x13A8. Their
  effective offsets are **64*q + {0,16,32,48}**. CS147 uses s24..27 loaded at
  PC0xDC8 and the corresponding0xEF4/0xF20/0xF4C/0xF78 family.
* The shader multiplies XYZ by reconstructed position and compares with the
  fourth scalar: these are **four numeric clipping planes per quad**, not texture
  records, dispatch records, or bindless descriptors. Keep `v_cmpx_nlt_f32`
  semantics (unordered-or-not-less), not an ordered comparison substitute.
* `ShadowQuad` is therefore64 bytes, four float4 bit patterns. Native byte range
  is `[0,64*count)` with `count<=350` for the clamped producer; retain CPU data
  until upload and native upload contents through the last PPPC use. Count0 must
  still preserve any source-required selected image work; the shader's own
  branch decides whether planes are used.

Port the CPU plane builder arithmetic directly from P:`029905F0:24–321` and
`0298FF80` into `shadow_quads.rs`: preserve scene-row selection, sincos/radius
policy, the counter append order and clamp. `029905F0` reads the **active camera
at game TLS -0x20**, then decodes its +0x400 packed origin; this is **not** the
absent renderer context at TLS -0x28. Native implementation takes the actual
camera/origin as a typed input instead of manufacturing either TLS object. Keep
reciprocal-square-root refinement/FMA/plane orientation order. Do not replace
four planes with an AABB, zero planes, or reinterpret the frame label as count.

This completes the split: CPU planes supply PPPC rejection; classification
counters/list generate class work; the **separate800-byte allocation** supplies
indirect XYZ. Their producer dependencies meet at reveal but their data is never
interchangeable.

## Actual reveal output stores and next owners

All18 selected variants load **two consecutive T# resources** starting at
`USER[2]+0x640` (one `s_load_dwordx16`). Exact load/store PCs and local sizes are
in `reveal-storage.tsv`, original code digests in `evidence.json`.

| ResourcePath | Semantic, title binding | Actual output / next consumer |
|---|---|---|
| `USER[2]+0x660` | class1`D21DC24E`, owner word+0x78; `0092F9B0:320–328` binds BE85BF0 | primary shadow resolve; BF0 is a **view of BE85BE8 backing**, creator P:`02F2DB00:1180–1213`. Sampled BE8 backing is bound by `00931B10:247–248` through C0369F4; weathering declares sampled use at `0633B210:214–222`. |
| `USER[2]+0x640` | class1`99822A87`, owner word+0x7A; `0092F9B0:330–338` binds `RetailPackedSceneColorWritableCompanion` | actual packed-scene companion writes, not another fake shadow target or the UI overlay |
| `USER[2]+0x620` | class1`7BBDA276`, owner word+0x6A → owner+0x28 | actual class list read in all18; some variants also store back a `0x4000` bit |

For CS137, output descriptors loadPC0x3F78, primary store0x3FAC, companion
store0x3FB4, then list read, OR-with0x4000, and store at PCs0x4000,0x400C,0x4014 respectively. CS138 stores at
0x2D24/0x2D2C and has no list store. Do **not** give all18 the same read-only list
access declaration. `reveal-storage.tsv` records the actual per-variant list
stores. Checkerboard variants2/3/5/11/12/14 use **8×16**, and four final image
store sites rather than two; other variants use16×16. Preserve their original
pixel mapping, not a16×16 replacement with half the work.

Resolve typed list accesses from the native owner as unsigned bit data; the old
unhinted reflection's `TexelBuffer comp:Float` is not authority to bitcast a
floating conversion. The code really ORs0x4000. Supply appropriate owner-derived
component hints or raw-u32 native buffer lowering. Storage-image component
formats likewise come from the actual adopted view/backing, never a texture
format guessed from a shader name.

Both output view ranges are actual normalized mip/layer ranges, not the
creator's sentinel request `mips15/layers4095`. BE8/BF0 are one backing and share
hazard state. `00931B10` is a proved CPU binding/reader edge, not proof which
pixels a first-world material samples; caller snapshot determines live consumers
and leases. Never claim range71 writes feed earlier range70 in the same frame.

## Branch/order/lifetime contract

Keep the upstream shadow authority's selections:

* range69 0644F760 prepares cascade target/camera/pass-list work; **not caster
  geometry**. Existing `ShadowDepthDraws`/shadow geometry jobs produce depth.
* range70 0644AFF0 selected minmax/classify/processing order; composite may invoke
  classification internally, and fallback011F3450 has its own entry context.
  Do not deduplicate by frame number or count static callsites as dispatches.
* range71 composite or async handoff according to owner+0x108 and selected scene
  flags; range82 reveal only on the actual reveal arm. The alternate async arm
  036BA9B9 is the distinct directional-shadow finalization in `async-finalize.md`,
  not implicit reveal/no-work. Its source selection is now closed; RT intermediate
  production remains an explicit required input.
* A plan preflights its mounted effect/selector/variation, real source inputs,
  normalized targets, N1 transform support, arrays/samplers and native scene
  dependencies before commands. Runtime selectors remain input, not loading
  constants. Both independently selected legacy/tiled paths remain in the frame.

Barrier/retention obligations for the exact allocations:

1. Native depth producer completion → sampled depth/minmax/classifier reads.
2. Initial clear storage writes → per-class counter/list producers and CS127
   reads/writes; same arguments generation throughout.
3. CS127 argument writes → **indirect-command read** of `[32*i,32*i+12)`; class
   list/counter writes → selected reveal shader reads. Both are needed.
4. CPU plane upload-write → PPPC scalar-buffer reads. Native sampled tables and
   samplers retained with all18 selected pipeline/descriptor sets.
5. Reveal storage-image writes on BF0/BE8 and packed-scene companion → actual
   subsequent sampled/storage/attachment consumers, including list read-write
   hazards for marked variants. Normalize subresources once per acquired lease.
6. Cross-queue async work uses a real producer-to-consumer completion dependency
   and queue ownership handling; the original label wait is only evidence of
   ordering intent. Do not release at CPU job return/parity flip/label-ready.

The common+218 source is closed in `reveal-native-index.md`; reveal uses its
checked recorder-private direct binding, **not generic array admission** or the
CS124 N1 adapter. Original static samplers remain unchanged. All18 original
stages and their full index census/pins are available; actual transformation,
reflection and typed native-source preparation remain implementation work. Keep an enabled
GI/RT branch required, including its scene/material/resource generations and
completion input. Never replace CS122/124 or a selected RT laser with the raster
clear/non-RT fallback just to record something.

## Worker fixtures / external publication

Author argument800-byte capacity and4-byte-offset checks; 25-slot initialization
versus18 reveal; 25×1×1 CS127 identity; shader-write→indirect-read barrier proof;
+0x18/+0x28 distinct-alloc aliases; exact four-plane64-byte CPU records; PPPC9–17
loads versus0–8 declarations; all18 output paths and checkerboard sizes; per-
variant list RW; normalized mip overlap; stale generation and async completion;
label-ready with missing writes must fail admission. Do not initialize padding
as a supposed original side effect. Compile privately and provide parent commands
without executing tests/GPU/title. Hook into `PreparedShadow`/`SelectedPass` and
return `RecordedStep` only for actual emitted commands, not a ready label.
