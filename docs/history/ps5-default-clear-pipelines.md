# PS5 retail default clear pipelines

The engine builds one default-clear vertex program and eleven pixel program combinations. The draw fallback at `0x022EDE80` consumes those combinations after the engine has chosen the attachment set and clear values. The native recorder can replace a verified uniform full-attachment clear at that boundary. The draw fallback and the DCC materialization compute path have different coverage and packing requirements. This analysis is static and establishes no title submission. [Clear preparation and DCC contract](ps5-clear-contract.md) · [Native clear recorder](ps5-native-clear-recorder.md)

## Program owner and semantic remap

The device helper calls `0x03949ED0` at `0x0851C8D5`. It registers `{0x0AAF7440, 0x2A7E}` at `0x03949F11 → 0x0394A3A0` with mode `0x40` and an empty name. It retrieves the linked program owner at `0x03949F1E → 0x03948FC0(owner, 1)`. The owner supplies technique dwords at `+0xC68`, 24-byte remap rows at `+0xC70`, and stage pointer tables at `+0xC38` for VS and `+0xC40` for PS. For each dword, `row = (word >> 15) & 0x1FF`. Read row byte 0 for the VS table index and byte 1 for the PS index. The shared VS is published from technique 0 at `0x03949F53 → 0x0E7691D0`.

The serialized twelve technique words start at blob-relative `0x277D`. Their extracted row indices are 0–11. The rows start at relative `0x27B1` and their first two bytes run `01 01` through `01 0B`, followed by `01 00`. The latter belongs to the serialized `EnableFastClear` entry at relative `0x2A66`. The eleven PS publications read words 0–10. This initializer publishes no PS for the last row. The next registration at `0x0394A089` uses a separate blob at `0x0AAF9EC0` of size `0x221C`, and selects compute stages through remap byte 5 and owner table `+0xC60`. The first output of that registration is `0x0E3BDDF0` at `0x0394A0DA`.

All 12 wrappers in the graphics blob have target 14 and Wave64. The `VS_Clear` wrapper at payload offset `0x1A4`, 608 bytes, advertises a hardware Gs stage. The technique uses it as the logical vertex program. The table gives offsets relative to the graphics blob and lengths in decimal. The PS context register `0x1C5` encodes color export modes by nibble. Mask is shader context register `0x8F`, separate from the engine's target write mask. All PS headers have Z export format zero. The fragment bodies export color only, so depth comes from rasterized vertex Z and the active depth/stencil state.

| Row | PS semantic | Payload offset / bytes | PS publication → stage slot | Pair call → result slot | Color mode / shader mask |
|---:|---|---|---|---|---|
| 0 | ClearInt32 | `0x66F` / 224 | `03949F6D → 0E3B5248` | `08543B1C → 0E3B5250` | `0x1 / 0x1` |
| 1 | ClearUint32 | `0x982` / 224 | `03949F87 → 0E3B5258` | `08543B44 → 0E3B5260` | `0x1 / 0x1` |
| 2 | ClearUint64 | `0xC95` / 224 | `03949FA1 → 0E3B5268` | `08543B6C → 0E3B5270` | `0x2 / 0x3` |
| 3 | Clear16Unorm | `0xFA9` / 240 | `03949FBB → 0E3B5278` | `08543B94 → 0E3B5280` | `0x5 / 0xF` |
| 4 | Clear16Snorm | `0x12CD` / 240 | `03949FD5 → 0E3B5288` | `08543BBC → 0E3B5290` | `0x6 / 0xF` |
| 5 | Clear | `0x15EA` / 240 | `03949FEF → 0E7691D8` | `08543A2C → 0E3B51F8` | `0x4 / 0xF` |
| 6 | ClearMulti4 | `0x190D` / 256 | `0394A009 → 0E7693E8` | `08543A54 → 0E3B5200` | `0x4444 / 0xFFFF` |
| 7 | ClearMulti2_F16_Uint16 | `0x1C4B` / 240 | `0394A023 → 0E3B5208` | `08543A7C → 0E3B5210` | `0x74 / 0x11` |
| 8 | ClearF32 | `0x1F6B` / 224 | `0394A03D → 0E3B5218` | `08543AA4 → 0E3B5220` | `0x1 / 0x1` |
| 9 | ClearF64 | `0x227B` / 224 | `0394A057 → 0E3B5228` | `08543ACC → 0E3B5230` | `0x2 / 0x3` |
| 10 | ClearF128 | `0x258C` / 224 | `0394A082 → 0E3B5238` | `08543AF4 → 0E3B5240` | `0x9 / 0xF` |

The fragment instruction bodies use attribute moves, packing where applicable, exports, and termination. Ordinary Clear exports four values via two FP16 round-toward-zero packs. Multi4 replicates those packs to four MRT exports. The two-output program uses the same first two raw input words for an FP16 pack to MRT0 and an unsigned 16-bit pair pack to MRT1. The UNORM16 and SNORM16 programs use their respective packed normalizing conversions. The 32-, 64-, and 128-bit families export one, two, or four raw 32-bit lanes. Int32, Uint32 and F32 have identical payload hashes, as do Uint64 and F64. Keep semantic format and numeric type in the native cache key even where executable bytes coincide.

## State keys and consumers

Each call to `0x08514DC0` passes the shared VS in RDI and selected PS in RSI, with RDX, RCX, R8, R9 and the seventh stack argument zero. This interner hashes stage identities through shader object fields starting at `+0x18`, combines stage metadata from `+0x38`, and looks up the resulting key in the cache at `0x0E3B51D0/+8`. A miss can allocate an aligned `0x218`-byte record through the engine allocator at `0x085151BA`. That record is a stage combination. Attachment formats, masks, and depth/raster state enter at other keys and consumers. Preserve those distinctions in a native Vulkan draw-pipeline key.

- **Color.** The 256-entry u16 table at `0x0E7691E0` is filled at `0x08544038`. Each bit selects an eight-byte target record whose channel write mask is `0xF` for that slot or zero. `0x08544028 → 0x0135D4B0` interns the state. `0x022EDFC5` indexes by the original target mask. In the native draw path carry active attachment locations and per-slot component masks independently of export shape. In particular, Multi4 means up to four exports, not four samples.
- **Depth/stencil.** The 24-byte state keys are interned by `0x02F34470`. The draw fallback inherits caller selection at context `+0x1221E`. `0x0198A16A–0x0198A1A9` and `0x022EDD43–0x022EDD7E` choose among four IDs. The key prefixes `[+0,+1,+2,+3]` are `01 01 08 01` for `0x0E7693E0`, `00 00 08 01` for `0x0E392A54`, `01 01 08 00` for `0x0E392A4E`, and `00 00 08 00` for `0x0E7BB7C0`. The `0x0E392A4E` store at `0x08543DD0` publishes depth test and write enabled, compare ALWAYS, stencil disabled. The earlier read-only LESS key `01 00 02 00` has its return discarded at `0x08543D48`. The changes separate depth test/write and the stencil path. The callers also set a separate stencil-related dword at `+0x12218` from the pending record. Color-only preparation at `0x0198A0B6–0x0198A113` selects `0x0E7BB7C0`, removes the depth binding at `+0x12510`, and supplies the inert vertex Z of 1.0 from `0x09C7A2DC`. The bound-depth path reads depth from the pending record at `0x0198A118`. Preserve the exact depth/stencil writes or preserve the untouched aspect. Do not treat every selected Z as a depth write. [Startup state evidence](ps5-startup-state-defaults.md)
- **Raster and topology.** `0x08543F07 → 0x02F35760` interns the 16-byte raster candidate `03 01 01 00 00 00 00 00 00 00 00 00 00 01 00 00`, published as byte ID at `0x08543F21 → 0x0E7693E2`. `0x022EDF78` uses the ID, and `0x022EE0D7` sets topology key 4. The fallback constructs vertices at `(-1,1)`, `(-1,-3)`, `(3,1)` with repeated depth and four raw color carriers. `0x022EE37D → 0x006E830(ctx,3,0)` emits the draw. Viewport, scissor, render area, layers, and sample state still determine the writes.
- **Configuration cache readers.** `0x085443D4` reads the default pair, combines it with mask 1, depth ID `0x0E7BB7C0`, raster and attachment configuration, and makes six calls to the state/configuration interner `0x025263C0` at `0x08544414–0x0854448A`. These vary key byte `+0x17` among runtime byte `0x0E7BBA94`, `0x1D`, and `0x1A`, first with `+0x18..+0x1F` zero, then with `+0x1F=0x14`. They do not issue the draw. `0x0252D281–0x0252D392` packs a format-selected pair into the same interner with mask table, depth preset `0x0E6B6664` and raster preset. `0x0363D85B` and `0x0363D9A4` re-intern ordinary Clear and Multi4 directly from their stage globals. Their associated state records use mask IDs 1 and 3 respectively, depth presets `0x0E7693E0` and `0x0E7BB7C0`, and raster preset `0x0E7693E2`. The ordinary bundle proceeds through `0x0363D97F → 0x08540FA0`.

### Draw selector

At `0x022EDE80`, RDI is the renderer context, ESI the color-slot mask, RDX the pointer to four raw 32-bit carriers, and XMM0 the binary32 depth. The stage-pair default is ordinary Clear. For exactly one set bit, look up the color view at `ctx+0x124D0+8*bit_index` and read its engine format byte at `view+0x13`. Both this selector and the separate `0x0252D281` configuration path implement the following single-format map.

| Engine format byte | Pixel semantic |
|---|---|
| `0x0B, 0x23, 0x38` | Clear16Unorm |
| `0x0D, 0x25, 0x3A` | Clear16Snorm |
| `0x10` | ClearF64 |
| `0x11` | ClearUint64 |
| `0x29` | ClearF32 |
| `0x2A, 0x3E` | ClearUint32 |
| `0x2B` | ClearInt32 |
| Other, including the `0x1C` output format | Clear |

Draw jump tables are at `0x09D4F8CC` and `0x09D4F8E8`. Configuration tables are at `0x09D5A0F8` and `0x09D5A114`. ClearF128 is published and interned but has no selection in these paths. A direct reference scan found its pair slot only at publication.

The draw selector loads active color count from `ctx+0x1251C`. The alternate pair is normally Multi4. When count is 2, the original mask is nonzero, slot 1 exists, and its format byte is `0x39` or `0x3E`, the alternate is the mixed two-output pair. This alternate wins if unsigned `bzhi(mask, active_count) >= 2` at `0x022EDFEC–0x022EDFF4`. The comparison is on the numeric mask, so even mask 2 can take the alternate. The original slot mask still drives the color write key.

The two direct E8 calls to the draw entry are `0x022EDDAE` and `0x0198A2C7`. In `PrepareSelectedRenderTargets` the latter is fed by grouping selected attachments with identical 16-byte pending values. The group loop resolves `color_view+8` to backing, reads backing `+0x12` as a one-based registry index from the table at `0x0E7BBC58`, and takes the pending tuple from `record+0x6C+80*u16(record+0x68)`. Candidates are compared bitwise at `0x0198A28E–0x0198A29A`. The submitted mask is that group and the depth word is the already selected value from `[rbp-0x888]`. Capture the selected backing identities, view format/range and render area at the owner before platform packet construction. [Resource creation and initial values](ps5-startup-target-resources.md)

## Native lowering and runtime shader decision

| Selected operation | Engine-boundary lowering |
|---|---|
| Ordinary Clear on a proven whole RGBA8 UNORM attachment with every component 0 or 1 | Use `record_full_attachment_clear` with the actual color view and exact range, area, layout, and sample count. Both endpoints survive the shader's FP16 packing and UNORM8 output conversion exactly. The startup auxiliary white and primary zero match this value/format check when their owning call selects equivalent coverage. |
| Selected depth, D32_SFLOAT positive zero, full logical coverage and depth-only write | The same recorder accepts the actual depth view. Verify depth/state selection and absence of a stencil write. If color and depth belong to one ordered operation, group them only where the recorder's native extent, layer and sample requirements match. |
| Uniform typed integer, float, normalized-16, or MRT clear | The current recorder rejects these additional numeric types or requires separate eligible views. A typed Vulkan attachment clear is a possible extension after checking exact per-slot conversions, export routing, untouched components and attachment coverage. Reproduce the shader's preconversion in the typed value where equivalent. The presence of a different embedded PS alone does not require SPIR-V. |
| Shader-only conversion with observable per-fragment data, incompatible partial component writes, or sample-dependent behavior with no fixed-function equivalent | Preserve the owner-selected draw or dispatch with runtime SPIR-V from the verified local program. A restricted render area or sample mask can use native fixed-function state where equivalent. Keep unsupported branches explicit until coverage, conversion and ordering are established. |
| DCC materialization through a reinterpreted storage alias | Follow the separate engine preparation branch and alias contract. A stored-fragment loop or packed update that differs from clearing every logical sample needs the exact update semantics. Do not infer this from MRT or the graphics family. |

The verified default fragment bodies have no resource accesses and carry uniform vertex inputs for the identified draw. No observed row by itself proves an unconditional requirement to translate a shader. A shader path remains necessary when a live draw requires fragment behavior that cannot be represented by the equivalent clear or fixed-function operation. Any translation must derive SPIR-V from the user's local dump and specialize the logical stage, native target formats/export conversions, locations and masks, sample state, and depth/stencil state. Keep generated variants local. The owner retains native attachment lifetime, layout transitions and queue ordering. The primary companion can access the same RGBA8 backing after attachment use and needs the actual consumer dependency. [Companion view](ps5-primary-companion-view.md)

## Original-byte guards and live capture

Checked against the local `_decomp/ps5-retail/eboot.elf` at file offset ELF VA + `0x4000`. The graphics blob SHA-256 is `47f44d4ea6a79784f499fa5b3e080a8a325e6f8d50b42dabd3f922230b8d1fe1`. Its first twelve bytes are `53 68 06 01 00 04 00 00 01 00 00 00`. The distinct compute blob SHA-256 is `e78d524f313f896123d938ff2611d59292440d500ad565320732ee08c15d538c`. Validate wrapper headers and verify local stage identity and bounds before using any offset. No canonical IDA edits were made.

| ELF VA | Original bytes | Meaning |
|---|---|---|
| `0x0851C8D5` | `e8 f6 d5 42 fb` | Device helper calls the program owner |
| `0x03949ED0` | `55 48 89 e5 41 57 41 56 41 55 41 54 53 48 83 ec` | Owner entry |
| `0x03949EF3` | `48 8d 15 46 d5 1a 07 b9 7e 2a 00 00 be 40 00 00 00` | Graphics region pointer, size, mode |
| `0x03949F3E` | `c4 e2 18 f7 3a 48 8d 3c 7f 44 0f b6 04 f9` | Extract technique remap row and VS index |
| `0x03949F53` | `48 89 35 76 f2 e1 0a` | Shared VS publication |
| `0x03949FEF` | `48 89 35 e2 f1 e1 0a` | Ordinary PS publication |
| `0x085439BA` | `48 8b 3d 0f 58 22 06` | Shared VS read |
| `0x08543A2C` / `0x08543BBC` | `e8 8f 13 fd ff` / `e8 ff 11 fd ff` | First and last of eleven pair calls |
| `0x08544028` | `e8 83 94 e1 f8` | Color state interner |
| `0x0252D392` | `e8 29 90 ff ff` | Format-selected configuration interner |
| `0x0363D85B` | `e8 60 75 ed 04` | Other ordinary Clear pair consumer |
| `0x0198A2C7` / `0x022EDDAE` | `e8 b4 3b 96 00` / `e8 cd 00 00 00` | Direct draw fallback calls |
| `0x022EDE80` | `55 48 89 e5 41 57 41 56 41 55 41 54 53 50 48 8b` | Draw fallback entry |
| `0x022EDFEC` | `c4 e2 68 f5 d6 83 fa 02 48 0f 43` | Numeric masked-count override |
| `0x022EE37D` | `e8 ae 04 d8 fd` | Three-vertex draw |

Capture both `0x0198A2C7` and `0x022EDDAE` on a pinned normal boot. Record slot mask, bound count and slot format bytes, selected pair and depth/stencil IDs, four original value words, depth word, stencil value/mask if selected, backing identities, ranges, viewport/scissor, effective sample mapping and mask, and ordered context. Correlate that capture with the draw or compute dispatch and actual submission. For the native recorder, associate the same engine selection with the live image/view, attachment layout, exact native sample count, queue sequence, and post-clear consumer. This distinguishes full attachment writes from draws or materializations that preserve prior pixels, samples or aspects.
