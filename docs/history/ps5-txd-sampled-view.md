# Retail TxdStore sampled views

The mounted `3A50F` heightmap is a 1536×1748, single-mip, single-layer `VK_FORMAT_R16_UNORM` image. Its default sampled view returns `(R, 0, 0, 1)`. The mounted companion dictionary `3A509` has 134 texture records. Across both members, all 135 records request texture flags `0x8` and view selector `2`, and the default sampled path yields 18 engine format and routing combinations. [Mounted record inventory](../../target/ps5-full-startup-class6-texture-records.tsv)

## Retail lookup

- After the texture backing call at ELF `0x00AC41E4`, `0x00AC4273` reads the word at texture `+0x4C` into the default view request. The caller initializes view request `+0x18/+0x1A` to zero, then calls `0x01BCABF0`, which fills the format at request `+0x1A` from texture `+0x3F` at `0x01BCAC5D`. The construction call at `0x00AC428B` passes the normalized request and texture.
- `0x01BCADB0 → 0x08516CB0` takes the ordinary sampled arm for request `+0x18 == 0` and with flags bit `0x20` clear. `0x08516D8D → 0x00219770` passes the engine format and the selector. At `0x0021981D` the selector call `0x01342F90` returns the hardware source encoding in EAX and four packed 3-bit channel selectors in the high dword of RAX.
- For each of these 18 default requests the sampled switch at `0x09D4ED38` agrees with the separate base table at `0x09E8DF00 + 8*(format−2)`. The format records at `0x09EC51A0 + 8*hardware_format` give the layout and numeric class. For heightmap engine format `0x38`, the sampled jump target `0x01342FBD` returns hardware format `0x07` and routing `0x204`. The format record is layout 2, numeric class 0, meaning 16-bit UNORM. The hardware encoding and destination channel selectors agree with the pinned reference decoder. [Format map](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/TextureFormat.cpp) · [Channel selection](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/ShaderResources.cpp)

| Engine | Hardware | Routing | Native Vulkan image format | Sampled RGBA |
|---|---|---|---|---|
| `0x0A` | `0x47` | `0xFAC` | `R16G16B16A16_SFLOAT` | R,G,B,A |
| `0x1C` | `0x38` | `0xFAC` | `R8G8B8A8_UNORM` | R,G,B,A |
| `0x1D` | `0x82` | `0xFAC` | `R8G8B8A8_SRGB` | R,G,B,A |
| `0x22` | `0x1D` | `0x22C` | `R16G16_SFLOAT` | R,G,0,1 |
| `0x29` | `0x16` | `0x204` | `R32_SFLOAT` | R,0,0,1 |
| `0x31` | `0x0E` | `0x22C` | `R8G8_UNORM` | R,G,0,1 |
| `0x36` | `0x0D` | `0x204` | `R16_SFLOAT` | R,0,0,1 |
| `0x38` | `0x07` | `0x204` | `R16_UNORM` | R,0,0,1 |
| `0x3D` | `0x01` | `0x204` | `R8_UNORM` | R,0,0,1 |
| `0x47` | `0xA9` | `0xFAC` | `BC1_RGBA_UNORM_BLOCK` | R,G,B,A |
| `0x48` | `0xAA` | `0xFAC` | `BC1_RGBA_SRGB_BLOCK` | R,G,B,A |
| `0x4A` | `0xAB` | `0xFAC` | `BC2_UNORM_BLOCK` | R,G,B,A |
| `0x50` | `0xAF` | `0x204` | `BC4_UNORM_BLOCK` | R,0,0,1 |
| `0x53` | `0xB1` | `0x22C` | `BC5_UNORM_BLOCK` | R,G,0,1 |
| `0x57` | `0x38` | `0xF2E` | `R8G8B8A8_UNORM` | B,G,R,A |
| `0x5F` | `0xB3` | `0x3AC` | `BC6H_UFLOAT_BLOCK` | R,G,B,1 |
| `0x62` | `0xB5` | `0xFAC` | `BC7_UNORM_BLOCK` | R,G,B,A |
| `0x63` | `0xB6` | `0xFAC` | `BC7_SRGB_BLOCK` | R,G,B,A |

## Native handoff

`resolve_txd_sampled_view(engine_format, texture_flags, selector)` returns a typed Vulkan format and component mapping, or refuses tuples outside the verified member set. A focused check passed for all 135 catalogued records and rejected an unsupported format, flags, and selector. The image owner must require the relevant format capabilities and enable `textureCompressionBC` for BC images. The view handles `0x57` channel order without changing storage bytes. The mapper leaves source tiling, mip and layer spans, image view type, and sampler ownership to the corresponding producer and consumer.

The retail ELF SHA-256 is `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. The lookup and data ranges matched the local full-texture-compression stage at PE RVA = ELF VA + `0x10000`. Canonical annotation batch anchors include `0x00AC4273` default selector load, `0x00AC428B` default sampled view call, `0x01342FBD` R16 UNORM sampled-format case, and `0x09D4ED38` sampled-format switch table. Preserve existing names and record the TxdStore use in comments. This verification used static data and the earlier mounted record capture.

## Adjacent mounted dictionaries

The upload-progress run reached the original `3A508` callback return and then stopped on engine format `0x18`. The sampled-format case at ELF `0x013430E0` returns hardware format `0x32` and RGBA routing `0xFAC`. The base table entry at `0x09E8DFB0` agrees. Format record `0x09EC5330` selects layout 9 and UNORM numeric class. Layout record `0x09EC57BA` describes four bytes in 10/10/10/2 component widths. The native `A2B10G10R10_UNORM_PACK32` stores R in the low ten bits and A in the high two bits. The two `3A512` textures use 32×32×32 one-mip volumes, each with a stock footprint and tight output of `0x20000` bytes.

| Members | Engine / hardware / route | Native format and channels | Transfer element |
|---|---|---|---|
| `3A512` | `0x18 / 0x32 / 0xFAC` | `A2B10G10R10_UNORM_PACK32`, R,G,B,A | 4 bytes, 1×1 texel |
| `3A511` | `0x41 / 0x01 / 0x800` | `R8_UNORM`, 0,0,0,R | 1 byte, 1×1 texel |
| `3A4FD` | `0x4D / 0xAD / 0xFAC` | `BC3_UNORM_BLOCK`, R,G,B,A | 16 bytes, 4×4 texels |
| `3A4FD`, `3A511` | `0x4E / 0xAE / 0xFAC` | `BC3_SRGB_BLOCK`, R,G,B,A | 16 bytes, 4×4 texels |

Original sampled switch targets for the last three rows are `0x01343019`, `0x0134325B`, and `0x01342FFB`. The mapper still requires flags `0x8` and selector `2`. The existing upload path already recognizes the Vulkan transfer geometry for all four formats and checks device capabilities. The tiler now admits their verified hardware encodings. The focused archive check covered 141 adjacent view tuples, including seven entries from the provisional `3A50D` join, and detiled 37 source mips across eight textures using the added formats. No title boot was performed. [Mounted frontier inventory](../../target/ps5-txd-frontier-inventory.tsv) · [Upload-progress trace](../../target/ps5-menu-regular-ui-txd-upload-progress.log)
