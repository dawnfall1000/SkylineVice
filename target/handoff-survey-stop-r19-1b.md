# r19-1b — format 0x73 is a known sampled format, not a supported 5080 attachment

**Integration:** the shared `sv_vkcore::vk_formats::engine_format_to_vk(0x73, 0)` already had the right row at r19 base `996b30f`. This branch adds source evidence and fixtures, not a duplicate mapping or an owner admission change. The r17–r19 message “has no verified Vulkan row” is from the keyedtarget owner's local code and identity-swizzle filter, not the shared table. Do not add `0x73` to that identity-only owner: the actual call is sampled + color attachment (`0x28`), and the RTX 5080 cannot create that packed attachment. A later owner must establish the actual writer/reader chain and preserve 4-bit quantization with a different native representation; do not silently substitute 5/5/5/1 or an unquantized attachment. No title boot.

## Retail evidence (ELF VAs)

ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`.

- `041EB2B3` writes `01 73 FF 00` to engine description `+6` (2D, format `0x73`, default selector, single sample). `041EB2AF` writes one mip, `041EB2D0/EE` supply flags `0x28`, and `041EB2F0` calls `0386A690` with return `041EB2F5` (the owner log prints this ELF value, not PE RVA). The returned root is published at `041EB304` to `0B3F54C8`.
- `01BCC554` accesses the base table `09E8DF00`; selector `0x73` gets `09E8E288`: `88 00 00 00 2E 0F 00 00`. `01342F90` indexes `09D4ED38` at `selector-2`; `01343145` independently returns `0xF2E00000088`. So the stock sampled AGC format is **decimal 136** (`0x88`), route `0xF2E`.
- The AGC descriptor at `09EC51A0 + 8*136 = 09EC55E0` is `13 00 00 00 00 00 00 00` (layout 19, numeric class 0). The layout at `09EC5760 + 10*19 = 09EC581E` is `01 01 01 01 04 04 04 04 04 04`: one texel per 1×1×1 block, four 4-bit channels. Engine stride row `09E8DE08` independently reads 16 bits, i.e. 2 bytes/block. The title’s clear conversion at `0327C5EC` loads the AGC pair, `0327CA45..CA71` retrieves the layout, and `0327D28A..D2F6` uses the numeric class and per-channel width to clamp to [0,1] and multiply by the unsigned `(1<<width)-1` mask. `0327C732..C741` decomposes the four 3-bit selectors, and `0327C7BC..C81B` uses selector-minus-four for real lanes.
- `0xF2E` yields selectors `[6,5,4,7]`: logical RGBA uses packed shifts `[8,4,0,12]`. Vulkan `B4G4R4A4_UNORM_PACK16` puts the low-to-high nibbles in `A,R,G,B`; use view swizzle `{G,R,A,B}`. `0x4321` therefore yields RGBA `3,2,1,4` divided by 15. The exhaustive fixture verifies all 65,536 packed words against the title route and its inverse. See the Vulkan Formats chapter for the Vulkan bit positions.

## Read-only provider comparison

- AnyPS5 pinned `184c5100`: `libSceAgcDriver/Graphics/src/TextureFormat.cpp:92,301–315` uses AGC 136 → `B4G4R4A4_UNORM_PACK16`, 2 bytes, source lanes `A,R,G,B`; `ShaderResources.cpp:82ff` maps descriptor selectors. All 71 base selectors also agree with the corresponding AnyPS5 sampled lookup VkFormat (only the plain lookup, not all conversion or storage routes).
- KytyPS5 `86a5da1` (`gpu_defs.h:387`, `gpu_format.cpp:77,155`) independently agrees on enum 136, 2 bytes, four channels, UNORM. It differs in native sampled VkFormat: `host_gpu/vulkanCommon.cpp:83` uses `R4G4B4A4_UNORM_PACK16`, with `ColorMappingAbgr` (`renderer/image/textureCommon.cpp:58–63`). These are different Vulkan bitfield names and compensating routes (for `0xF2E`, composed Kyty route is `G,B,A,R`, same packed shifts). The providers differ on attachment fallback: Kyty changes 4/4/4/4 to 5/5/5/1 when unsupported (`textureCommon.cpp:69–80`), whereas AnyPS5's color-export case (`Graphics/src/State.cpp:1216`) uses `R16_UINT` with explicit 4/4/4/4 packing. Neither fallback was adopted. No reference code copied.

## Census and refusal audit

The checked-in generator compares all 128 census selectors with the retail ELF, including base-table bytes, sampled switch targets, descriptor/layout bytes and strides for each emitted image row. The Rust census fixture checks the shared table's 71 mode-0 image rows against the census; other selectors are holes, sentinels, or selectors without a base-table entry, not missing native image mappings. The existing GPU matrix isolated four already-mapped but unsupported sampled formats `06/07/08/16` on this device. No additional missing mode-0 mappings were evidenced.

| r17–r19 refusal | Proven selector and actual gap |
|---|---|
| `041EB2F5` keyedtarget | `73`, sampled map already present but owner forbids nonidentity and hardware lacks native packed color attachment. |
| `041FDD08` keyedtarget | `37` or `76` (`041FDB7A..BA6` selects via byte `0B9AB678`; log cannot distinguish). Both shared rows have R16_UNORM sampled interpretation and D16_UNORM depth role. `041FDCFE` supplies `0xC8` (depth + storage + sampled), rejected as unlowered combined depth/storage owner semantics; not a missing format. |
| `01BC74B0/FA` G4 | `23` R16G16_UNORM, `0x88` sampled + storage; eight-mip shape, not a missing format. |
| `01BC787C` G4 | `38` R16_UNORM, `0x88` sampled + storage; three-mip shape, not a missing format. |
| `0386B3CB` G4 | `1D` RGBA8_SRGB, `0x28` sampled + color; zero selector. The r19 tree has an existing caller-qualified path, but the log refused it; leave runtime authorization/reachability separate from format proof. |

`target/census/format-agc-engine.tsv`: 71 rows, 63 distinct decimal AGC keys, one row per engine selector. Preserve many-to-one joins: e.g. decimal 7 → `37/38/76` even with the route, decimal 56 → `1C/57` (distinguishable by route). Decimal 20 → `2A`, not engine `20`; decimal 136 → `73`. This is a base-format index, not proof of producer identity or of override/depth-plane formats (notably sampled `0x3D` has a selector-driven route).

## Verification

- `CARGO_BUILD_JOBS=2 SKYLINEVICE_FORMAT_CENSUS=D:/SkylineVice/target/census/row252-formats.tsv cargo test --locked -p sv-vkcore --target-dir D:/SkylineVice/target/wk-r19-1b --test vk_formats -- --include-ignored --nocapture`: **5 passed**. RTX 5080, Vulkan 1.4.357, driver `0x9b4bc000` (621.40). `0x73` optimal mask `0x1d401`: sampled + transfer-dst image and swizzled view created; adding color attachment returned `VK_ERROR_FORMAT_NOT_SUPPORTED`. `vulkaninfo --show-formats` also reported no color feature for other packed 4444 channel orders, including the identity-order `A4R4G4B4`. For `23`, `38`, and `1D`, the exact caller usage combinations above created images and views (fixture extent 8×8/one mip, not the real producer's mip/extent admission). The broader matrix created 165 views. The round-trip is CPU encoding/decoding, not GPU readback.
- `py -3.12 tools/census/format_agc_engine.py D:/SkylineVice/_decomp/ps5-retail/eboot.elf D:/SkylineVice/target/census/row252-formats.tsv` reproduced the committed TSV byte for byte.
- Canonical IDA queue (no write by this worker): `09E8E288` `RetailEngineFormat73BaseEntry`, `09EC55E0` `AgcFormat136NumericLayoutEntry`, `09EC581E` `AgcLayout19PackedUnorm4444`, `09E8DE08` `RetailEngineFormat73StrideBits`, `01343145` annotate sampled case, `041EB2B3` annotate keyed-target recipe and `041EB2F0` its consumer call. Preserve existing labels on tables, and distinguish static format proof from unresolved native attachment lowering.
