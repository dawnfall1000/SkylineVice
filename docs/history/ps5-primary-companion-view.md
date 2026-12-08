# PS5 retail primary output companion view

The normal primary output slot has two views of the same single-sample RGBA8 UNORM allocation. The companion is a whole-image, writable-capable shader view. The observed producer requires a storage-capable output image in addition to the color-attachment use. A Vulkan swapchain image can back both views when the actual SDL surface and the selected format support their combined usage. [Retail resource layout](ps5-startup-target-resources.md) · [Native constructor](ps5-startup-target-constructor.md)

The pinned run reached the title's device-stage request with 3840×2160, two title slots, format `0x1C`, option byte `0x10`, usage `0xA8`, and four zero float components. Its native constructor rejected the option before creating resources, and `ENGINE_DEVICE_STAGE_RESULT` recorded AL=0. The evidence below comes from the original ELF. The run did not reach the companion constructor or its readers. [Pinned boot trace](../../target/ps5-primary-target-normal-coordinator.log#L503)

## What the producer creates

1. The copied config byte at `+0x194` bit 7 gives description `+0xD=0x10` in `0x0851DEB0`. The output helper `0x085218E0` maps that to `0xA8` at `0x08521944` and passes it to the backing constructor at `0x08521951`. The flags remain on backing `+0x0E` through the copy at `0x01BCC425`. The extra bit `0x80` also changes the registry initialization path at `0x01BCB50E → 0x01BCB730`, which supplies value 5 where the ordinary path supplies 1.
2. The color view is published by `0x08521990`. `0x0852199C` loads `color_view->backing` from `+8`. `0x085219F8` checks the option, and `0x08521A45` calls `0x01BC9780` with that same backing in RDI. EDX is zero for a fresh companion record. The helper allocates a separate 32-byte view record and writes the same backing at record `+8` on the owned path at `0x01BC9D0C`. The companion descriptor contains the image's existing data address originating at backing `+0x18`. There is one image allocation per slot.
3. The 28-byte view request starts with the literal copied at `0x08521A03` and is followed by `0xFFF` at request `+0x10) and eight zero bytes at `+0x14`. Its dword `+0` is 2, starting mip `+4` is 0, mip count `+8` is 15, and starting layer `+0x0C` is 0. For the normal `0x1C` output the format tests leave request `+0x18` zero. `0x01BCABF0` normalizes the counts to one mip and layer and copies backing format `+0x3F` to an unset format override at request `+0x1A`. With the whole-image selection, record `+0x12/+0x16` stores the sentinel `0xFFFFFFFF/0xFFFF`.
4. On that path `0x01BC9CA5` invokes the descriptor builder with EDX=1. `0x01BCAE27` derives geometry and format from the backing and normalized view request. The format selector receives engine format `0x1C` and request selector 2 through `0x08516D8D → 0x0021981D → 0x01342F90`. Its jump-table entry `0x09D4EDA0` selects `0x013430D1 → 0x013432A3`, returning format ID `0x38` and channel routing `0xFAC` (RGBA). Thus the companion keeps the primary's RGBA8 UNORM format and full extent.
5. `0x01BCAE3D` sets descriptor input `+0x40` bit 1 for EDX=1. `0x08F251D0` validates that mode separately at `0x08F2545F`. At `0x08F25555` it requires bit 8 of the per-format capability table and checks the channel routing through `0x0133F9A0`. For ID `0x38`, the capability entry is `0x00743BFB`. These checks establish the writable-capable view setup. They do not establish which shader first uses it or the direction of that operation.

The successful path publishes the returned pointer to `primary_companion[index]` at `0x08521A51`. The primary array is rooted at `0x0E7BBB60` and the optional secondary companion array at `0x0E7BBB70`. Both sets use the same per-slot helper. The no-option path writes a null companion. The option path also writes the returned pointer directly and sets success after the main color view succeeds, without a second AL check specific to the companion. For native publication, build and preserve both views when the option is set and report an actual creation failure before exposing a partially initialized slot.

## Readers, access and ownership

- **Startup bind.** The worker at `0x06F64C74/0x06F64C8C` selects only the color record from `0x0E7BBB58` before binding and preparation at `0x06F64CC0/0x06F64CF7`. Its call is not a companion access.
- **Earliest primary frame reader found by direct array references.** `0x0384C2BE–0x0384C2DA` fetches the companion at the current index, stores it at `[rsp+0x160]`, then compares the companion backing pointer against the current color backing. Null or differing backing clears the equality flag. The same function binds color in its frame path at `0x0384C4F4`. Its later gated arm at `0x038562B1` uses that equality flag. At `0x03856317` it records `0x0023F890(context,1,backing,packed_range,0x85)` from the saved companion. The preceding resource operation at `0x038562AC` uses operation `0x83` for the preceding render target. `0x0023F890` indexes the engine resource registry by the backing ID and consumes the range and operation. This confirms same-backing access bookkeeping and order on that CPU path. It does not by itself prove a shader load, sample, store or a specific pipeline stage. Trace descriptor consumers or the active shader when the runtime crosses this branch. [Earlier resource-state evidence](ps5-clear-contract.md)
- **Secondary counterpart.** `0x011F57B3` reads the secondary companion indexed by the same selected output index when the secondary and mode gates permit. Its `0x011F5815` call uses `0x85` with the whole-resource sentinel. It is an additional bookkeeping reader with its own gates.
- **Teardown and recreation.** `0x044A2F59–0x044A2FC1` releases the companion descriptor through `0x01BCBAB0`, frees its wrapper, then clears the slot before releasing the corresponding color record. `0x044A31F8` re-enters output construction after teardown. The shutdown loop also loads the companion array at `0x08533D55` and frees it at `0x08533E4D`. Keep both views under the native output owner and retire GPU work before releasing either view or recreating a slot.

## Vulkan eligibility

- Accept the verified `format=0x1C, option_byte=0x10, usage_flags=0xA8` combination as a primary-specific path. Add `VK_IMAGE_USAGE_STORAGE_BIT` to `VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT` in the required/swapchain usage for that variant. Allocate a separate 2D color-aspect companion view of the same acquired `VkImage` and `VK_FORMAT_R8G8B8A8_UNORM`, mip 0 and layer 0. A mutable-format flag or second `VkImage` is unnecessary for this representation. Keep the ordinary `0x28` behavior and leave other format overrides gated.
- Require the actual SDL surface to advertise `R8G8B8A8_UNORM / SRGB_NONLINEAR` and the combined image usage for the chosen present mode. Check optimal-tiling storage format support and the combined image format properties on the actual physical device. Local `vulkaninfo --show-formats` on the RTX 5080 showed the format/colorspace and both usage bits on its Win32 probe surface, as well as color-attachment and storage features for optimal-tiling RGBA8 UNORM. The active SDL surface still needs its own query. If the combined usage fails on that surface, a native offscreen image shared by the same two views needs an explicit presentation operation. Dropping the companion or silently switching to sRGB would change the observed resource contract. [Swapchain usage requirements](https://docs.vulkan.org/refpages/latest/refpages/source/VkSwapchainCreateInfoKHR.html)
- The view supports a native storage-image binding with an exact `Rgba8` shader declaration if the recovered shader uses it in that role. Select sampled-image usage and a sampler only where a consumer establishes sampling. Transition and synchronize the actual acquired image across attachment writes, subsequent shader accesses and presentation. The recovered bookkeeping motivates that dependency, while the actual shader binding and pass determine stage masks, access masks, image layouts and any feedback rules. Creation by itself does not authorize an extra shader operation. [Storage image format requirements](https://docs.vulkan.org/guide/latest/storage_image_and_texel_buffers.html) · [Image descriptor layouts](https://docs.vulkan.org/spec/latest/chapters/descriptors.html)

## Byte anchors and next capture

The anchors below were read from `_decomp/ps5-retail/eboot.elf` at ELF VA + `0x4000`. The canonical IDA remained read-only. The array reader search covered direct RIP-relative references and was checked against disassembly.

| ELF VA | Original bytes | Evidence |
|---|---|---|
| `0x0852199C` | `49 8b 7d 08` | RDI gets the color view's backing |
| `0x085219F8` | `41 f6 46 0d 10` | Companion option gate |
| `0x09AB0C60` | `02 00 00 00 00 00 00 00 0f 00 00 00 00 00 00 00` | Texture-view request seed |
| `0x08521A45` | `e8 36 7d 6a f9` | Companion view construction |
| `0x08521A51` | `48 89 01` | Slot publication |
| `0x01BCAC63` | `8a 5f 3f 88 5e 1a` | Default view format from backing |
| `0x01BC9CA5` | `e8 06 11 00 00` | Descriptor build call |
| `0x01BCAE3D` | `41 88 44 24 40` | Descriptor mode flag |
| `0x09EC5AB0` | `fb 3b 74 00` | RGBA8 UNORM format capability entry |
| `0x0384C2BE` | `48 8b 0d 9b f8 f6 0a` | Primary companion slot array read |
| `0x0384C2DA` | `48 3b 47 08` | Same-backing comparison |
| `0x03856317` | `e8 74 95 9e fc` | Primary companion resource operation |
| `0x011F5815` | `e8 76 a0 04 ff` | Secondary companion resource operation |

On the next pinned normal boot, capture the backing, normalized format/range and companion identity at publication or the native equivalent, the actual SDL format and supported usage flags, and the per-frame acquired index. Correlate that slot with the equality test and `0x85` reader, then trace the actual descriptor load and following shader submission before claiming a rendered result.
