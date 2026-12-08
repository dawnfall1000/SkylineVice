# PS5 retail startup default sampler

The startup call at `0x085440CC` publishes a sampler ID at `0x0E392A58`. The interner produces a 16-byte console descriptor on a miss. The verified downstream paths read the ID into CPU records. Publish the logical default eagerly on the native renderer owner. A Vulkan sampler can be created on its first translated binding, once the actual sampling operation is known. The startup call supplies no image view, shader binding or command submission.

## Producer and exact input

The incoming scratch record is at RBP−`0x230`. The stores at `0x08543BE9/0x08543BF4/0x08543C8F/0x08543C97` create all 36 bytes. They write qword `0x0000000001010100`, dword `0x00150101`, 16 zero bytes, and qword `0x4140000000000000`, in that order. This independently reproduces row `0x85440cc` in the startup audit. [Startup state inventory](../history/ps5-startup-state-defaults.md) · [Extracted keys](../../target/ps5-state-defaults-keys.tsv)

```text
00 01 01 01  00 00 00 00  01 01 15 00  00 00 00 00
00 00 00 00  00 00 00 00  00 00 00 00  00 00 00 00
00 00 40 41
```

The observed stop at `0x085440A3` begins the stock transition from alpha-only prewarm to late blend setup. Stock restores eight color write-mask bytes to `0xF` at `0x085440A8..0x085440BD`. These writes concern the color scratch record at RBX. The sampler uses the separate RBP-relative key. It acquires `0x0E392A20` at `0x085440C0`, calls `0x0394CFE0` at `0x085440CC`, saves EAX, unlocks at `0x085440D7`, then stores the u32 ID at `0x085440E6`. The next instruction at `0x085440ED) resumes blend-key mutation using AL=1, R13W=`0x0102`, RDI=R14=lock and the restored color scratch. A translated sampler stage can cover `[0x085440A3,0x085440ED)` with a separate guard at the end. Running the stock blend successor requires those original prerequisites.

### Interning and materialization

- `0x0394CFE0` copies all 36 bytes to stack scratch. Key byte `+0` is an explicit slot tag on the nonzero branch. That path can check a stored key and trap on disagreement at `0x0394D3B5`. The startup byte is zero and selects automatic hash lookup at `0x0394D0EE`. The returned ID comes from the cache or the counter at `0x0E392A40`. It is independent of the zero input tag.
- The auto path probes the hash table at `0x0E392A10` with capacity/count at `0x0E392A08/+4`. On a hit `0x0394D36E` returns the cached ID without rewriting the descriptor. On a miss it can grow the table at `0x0394D37E`, copies the key to `0x0E391808 + 36*ID` at `0x0394D32C/338`, and calls the packer at `0x0394D33D → 0x0394D3F0`. The caller holds its lock over all of this, then publishes the scalar ID. Store or allocation failures in that legacy path cannot be treated as a successful publication.
- `0x0394D3F7..0x0394D430` addresses the descriptor at `[0x0E3BECD0]+16*ID`. The existing buffer is allocated by `0x0851A3A0` (size `0x800`, alignment `0x10`) and published at `0x0851A3BB`. It is passed to the renderer table registration at `0x0851A53A` and freed on teardown at `0x08532185`. The default path writes CPU-side descriptor memory and does not allocate a new GPU resource or record work for that descriptor.

## Lowered sampler

Original packer output for this key, in little-endian dword order, is **`00000000 00FFF000 0A500000 00000000`**. The first entry in each axis table (`0x09E8CFA0/0x09E8CFF0/0x09E8CFC8`) combines to qword `0x00FFF00000000000`. The flag word `[key+0x0A]=0x0015` sets the XY and mip filter fields at `0x0394D45E..0x0394D565`. Bias float `+4` is zero, and `+8=1` yields no anisotropy bits. Comparison gating via key bit `0x80` at `+0x0A` stays cold. Four zero border floats at `+0x0C` leave the border selector at zero. Tail floats `+0x1C=0.0` and `+0x20=12.0` are part of the 36-byte identity. This packer does not use either to set the descriptor LOD range.

| Property | Pinned AnyPS5 decode of the four words |
|---|---|
| Address modes | Repeat U/V/W (all raw axis encodings 0) |
| Filtering | Linear magnification and minification (raw 1 each), linear mipmap blend (raw 2), weighted-average reduction |
| LOD | min 0, max `4095/256 = 15.99609375`, primary and secondary bias 0 |
| Coordinates and anisotropy | Normalized coordinates, anisotropy off |
| Compare | Encoded compare op NEVER. The binding selects whether comparison is enabled. AnyPS5's shader resource path sets this from the binding's `samplerDepthCompare`. |
| Border and other switches | Transparent black, unused for repeat. No forced sRGB/degamma or nonseamless-cube flag. Raw perf-mip value 0x0 and perf-Z 0x0. |

Use the native description directly. Keep sampler comparison enabled or disabled according to the proven sampling operation and preserve the encoded comparison function where needed. The startup recipe does not choose an image format or force shader transformation. [Pinned sampler decode](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/GuestSamplerResource.cpp) · [Pinned shader resource binding](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/ShaderResources.cpp)

## Real readers and adjacent state

These are static consumer edges, ordered by address within the direct reference scan. The scan does not give boot-time execution order or cover all indirect consumers.

| Consumer | Verified operation |
|---|---|
| `0x0149EE26 → 0x0148E620`, direct read `0x01491298` | On the path with an owner and both bits in `[R15+0xD0] & 0x18` set, reads the startup ID and copies it to record `+0x58/+0x5C` at `0x014912A5/FC`. The alternate branches copy IDs from per-owner entries around `+0x660`. This is the lowest-address verified direct load and a real CPU state dependency. |
| `0x0374D1C0`, `0x0374D5EC/0x0374D6A7` | Broadcasts the ID into four dword slots at output `+0x880` plus the current record offset. Neighboring stores fill texture table indices separately. Callers `0x0374E855/0x0374ED60` subsequently copy `0xE40` bytes of the populated block. Preserve the sampler identity as a logical field wherever this record is lowered. |
| `0x06367688/0x063686E3/0x06369720/0x0636AA94/0x0636BC13`; mirrors at `0x063A3263/0x063A42E1/0x063A535B/0x063A66D3/0x063A7836` | These LEAs select the address of the default u32 or a per-flag alternate at `[0x0D748E00]+0x38/0x3C/0x40/0x44`. For example `0x06367A41/53` dereferences and stores the selected ID. `0x0636BC69` and `0x063A7885` additionally load the startup ID for three sibling fields. They are CPU selection and record-population edges. Placement near PSML-related work and use of an indirect pointer do not identify a PSML firmware input or a shader binding. |

The direct loads above establish that a default tag is needed by native record builders if those paths are translated. The final binding and first sample using this particular ID are still unverified. A CPU record populated with a sampler ID is insufficient evidence of an actual sample.

- `0x0E392A44` is the sampler LOD-bias policy byte and `0x0E392A48` its float. `0x085145B0..0x08514677` updates policy and rebuilds active tagged entries. The PSML owner at `0x062E5F50` has the analogous path at `0x062E6371/87` through the rebuild call at `0x062E63FA`. Related paths use the same table at `0x062E7B51/0x062E97D7/0x062ECDED`. They copy a key, apply the effective float to scratch `+4` subject to policy and key byte `+8` bit 5, and repack. The walker skips rows whose first key byte is zero. The startup auto key has that zero byte, even when it has a materialized descriptor and a published ID. Do not globally retune this sampler on the strength of the adjacent bias references. Translate bias policy at the proven tagged-sampler producer and carry effective bias into later sampler lookup. [PSML owner and frame boundary](../design/ps5-upscaler-boundary.md)
- `0x0E392A54` is the preceding u16 stencil preset, written by `0x08543EA0`. The candidate references at `0x0198A17A/0x022EDD4C` actually decode to LEAs targeting that stencil slot. `0x0E392A5C/0x0E392A5E` are separate u16 late blend IDs from `0x085441D0/0x085441FF`. A displacement followed by four more bytes can falsely appear to address the next adjacent slot. Decode operands and widths before assigning any of these readers to the sampler.
- Text startup separately calls the same interner at `0x0394CF4C/0x0394CF6A`, zeroing its own key word `+0x0A` between calls. It discards the return values. Those calls need independent identity and use-site evidence. They do not prove this default sampler is used by the font. [Camera and text-state producers](../history/ps5-post-ampr-context-producers.md)

## Eager and lazy work

Require the existing renderer publication and successful stencil, raster, color-mask and alpha-prewarm stages before registering the default. Preserve ordered startup visibility and provide one stable owner-scoped logical identity if any translated CPU record can read it. Retain the fully specified sampling state so a later lookup yields a usable configuration. Repeated lookups reuse the identity. Resolve the real Vulkan sampler lazily when the native descriptor writer knows the image view and sampling mode, or create it earlier if that writer requires a handle before recording begins. A failed Vulkan creation must stop the consuming pass before binding. Missing prerequisites or failed logical publication must stop startup before the next stage.

Only the logical default is required here ahead of its CPU readers. Tagged sampler refresh, alternate sampler records and unrelated blend or text defaults can remain deferred up to their own verified consumers. Earlier fixed-state presets required by post-AMPR lookup still have to be available at that lookup. Keep the legacy ID, descriptor table, PSML refresh and their CPU readers guarded wherever unported. Do not publish a fake numeric ID or a Vulkan handle into `0x0E392A58`.

## Native table owner (r77)

`0x0854399C` is the only caller of `0x08517CA0`, which is the only allocator of the S# table (`0x0851A3A0` → `0x0851A3BB`). The stage retargets that call to `skylinevice_initialize_device_stage`, so that stage claims the table explicitly (`claim_sampler_table`). The cell stays null. `install_sampler_owner` is the sole hook at `0x0394D3F0`. Under the claim it publishes `slot → SamplerSpec` and returns to the caller. It skips the stock S# writes and the custom border palette (`0x0E3BF340/0x0E3BF360/0x0E3BF370`); nothing else references that palette.

The behavior depends on the table cell and the claim:

- **Live table:** the packer runs stock.
- **Null table with no claim:** the packer stops at the thunk's UD2.
- **Unrepresentable key or slot ≥ 0x80:** the packer stops at the thunk's UD2.

The ELF has five direct `[0x0E3BECD0]` sites: `0x0394D3F7`, `0x0851A3BB`, `0x0851A4DB`, `0x08532179` and `0x085321C3`. They are confirmed by a raw disp32 scan and decode. There are no LEA or relocation references. The two teardown sites are null-tolerant. S# contents reach the GPU only through the bank V# built at `0x0851A4DB`. Its shader reader `USER[0]{0x0}[]` is lowered by the binder onto `sampler_bank` and `sampler_for_published_slot`.

## Byte verification

ELF SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a` and stock pinned PE `target/ps5-boot-current/retail.exe` SHA-256 `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`. The pinned AnyPS5 checkout is `184c5100c16702818cf09639a47ff1b17024943a`. For text, ELF file offset is VA+`0x4000`, SELF offset is VA+`0x485D0`, and PE RVA is VA+`0x10000`. Window ends are exclusive.

| ELF span | Result |
|---|---|
| `0x085440A3..0x085440ED` | All 74 bytes match. SHA-256 `57fa2b2fb35508ebf71c44aeff919639669dd2693741844d5e707c3775e7a08e`. Entry starts `b0 0f 4c 89 f7`, call is `e8 0f 8f 40 fb`, ID store is `44 89 3d 6b e9 e4 05`. |
| `0x08543BE9..0x08543C9E` | All 181 bytes match, covering all input stores. SHA-256 `011778b7957adbb0b59391423fc4d3bdf17682dc913ca8d4fdbfd1c5c9a9db97`. |
| `0x0394D3F0..0x0394D5D2` | All 482 bytes match, including the default packer route and its return. SHA-256 `a9e775c3371666c52753417304ce53ca2fcd348341e930b922a80afe668e6cff`. |
| `0x01491288..0x01491301`, `0x0374D5EC..0x0374D6B1`, `0x062E6387..0x062E6412`, `0x0636BC57..0x0636BC7C`, `0x063A787C..0x063A7896` | All compared CPU reader and rebuild bytes match. |

Suggested IDA aliases for the canonical writer are `InternSamplerDescription` at `0x0394CFE0`, `PackSamplerDescriptorForSlot` at `0x0394D3F0`, `DefaultLinearRepeatSamplerId` at `0x0E392A58`, and `publish_default_linear_repeat_sampler` at `0x085440E6`. Keep existing names and add verified roles in comments. No title execution or canonical database writes were used in this verification.
