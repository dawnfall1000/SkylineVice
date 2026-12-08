# PS5 retail startup stencil defaults

The four calls after ELF `0x08543DD8` intern depth/stencil descriptions on the existing renderer worker. Publish four fixed-size native recipes in order after the eight depth-only recipes. All four use one stencil state for both faces. The draw owner supplies the reference separately. The startup calls need neither a GPU submission nor a pipeline object.

## Exact keys

At `0x08543DCB` AL becomes 2. `0x08543DD8` writes it to key byte 2. The caller sets both depth enables and stencil enable, restores both front masks to FF, and copies the four stencil test and op bytes from `+0x06` to `+0x0A` for the first recipe. The second changes the depth compare to 7 and front write mask to 0. The third rewrites depth compare and both stencil compares to 8, with both front masks FF. The fourth clears the two depth enables. Independent decoding of these mutations and the incoming depth-only key matches rows 9–12 in the extracted key TSV. Each call goes to `0x02F34470` under the title lock at `0x0E392A20`.

| ELF call | Full 24-byte key | Return |
|---|---|---|
| `0x08543E03` | `01010201ffff010103060101030600000000000000000101` | Discarded. Interning can still retain a cache entry. |
| `0x08543E25` | `01010701ff00010103060101030600000000000000000101` | u16 at `0x08543E51 → 0x0E7691C0` |
| `0x08543E64` | `01010801ffff010103080101030800000000000000000101` | u16 at `0x08543E77 → 0x0E7693E0` |
| `0x08543E8D` | `00000801ffff010103080101030800000000000000000101` | u16 at `0x08543EA0 → 0x0E392A54` |

| ELF call | Depth test / write / compare | Stencil compare, both faces | Fail / pass / depth-fail, both faces | Stencil read / write mask, both faces |
|---|---|---|---|---|
| `0x08543E03` | on / on / LESS | NOT_EQUAL | KEEP / REPLACE with test reference / KEEP | `FF / FF` |
| `0x08543E25` | on / on / GREATER_OR_EQUAL | NOT_EQUAL | Encoded KEEP / REPLACE with test reference / KEEP. Zero write mask makes all three effectively KEEP. | `FF / 00` |
| `0x08543E64` | on / on / ALWAYS | ALWAYS | KEEP / REPLACE with test reference / KEEP | `FF / FF` |
| `0x08543E8D` | off / off / ALWAYS (encoded) | ALWAYS | KEEP / REPLACE with test reference / KEEP | `FF / FF` |

Stencil test is enabled and depth bounds are disabled in all four. Depth-disabled stencil still replaces on the passing path. Preserve the stencil aspect and preserve depth when depth writes are disabled. The second recipe needs the real stencil test despite its zero write mask. [Startup state family inventory](ps5-startup-state-defaults.md) · [Extracted keys](../../target/ps5-state-defaults-keys.tsv)

## Register evidence and reference source

- At `0x02F34756..0x02F347ED`, key bytes `+0/+1/+2/+3` provide depth test/write/compare and stencil enable. `+0x09/+0x0D` supply front/back stencil comparison. Encoded comparisons 2 through 8 become register values 1 through 7. Key `+0x0E` feeds the separate-back enable at bit 7 and `+0x0F` feeds depth bounds bit 3. Both bytes are zero here. The emitted depth-control words are `0x00500517 / 0x00500567 / 0x00700777 / 0x00700771`, respectively. The back compare fields are encoded and ignored when separate-back enable is clear. AnyPS5 independently decodes depth compare at bits 4–6, front stencil compare at bits 8–10, back at bits 20–22, and copies the entire front state to the back when bit 7 is clear.
- At `0x02F3483D..0x02F3491A`, front stencil-fail/pass/depth-fail use key `+0x06/+0x08/+0x07`, with back equivalents `+0x0A/+0x0C/+0x0B`. Raw key opcode 1 indexes register opcode 0 and key opcode 3 indexes register opcode 3. The relevant tables start at `0x09C883E0/0x09C8E140/0x09C867C0` and `0x09C851C0/0x09C8FFE0/0x09C80860` in the same order. The shared stencil-control value is `0x00030030`. AnyPS5 decodes each face's nibbles in fail/pass/depth-fail order. Register opcode 0 is KEEP, and 3 replaces with the stencil test value.
- At `0x02F347FC..0x02F3482A`, key `+0x04/+0x05` are the front read/write masks and `+0x12/+0x13` are the separate-back masks. Key `+0x16/+0x17` are the operation-value bytes, both 1. The constructed ref-mask words put test reference in bits 0–7 (initial placeholder zero), read mask in bits 8–15, write mask in bits 16–23, and operation value in bits 24–31. Front templates are `0x01FFFF00 / 0x0100FF00 / 0x01FFFF00 / 0x01FFFF00`. The separate-back template is `0x01000000` in all four, but the effective back uses front. Opcode 3 uses the test reference and leaves the operation value unused.
- `0x02F34488/8C/93` feeds all 24 key bytes into the cache hash. In the constructor, bytes `+0x10/+0x11/+0x14/+0x15` are zero here and have no recovered register role. Their broader meanings remain opaque. Keep them in byte evidence for lookup identity. They supply no verified native pipeline or shader field. [Pinned AnyPS5 register decoder, `stencilFace` and `decodeDepth`](../../external/AnyPS5/core/libs/prx/libSceAgcDriver/Graphics/src/State.cpp)

At `0x00129F8E..0x0012A013`, the title resolves the depth/stencil state object. With no depth view, it selects disabled state `0x0E7BB7C0`. It reads both ref-mask templates at object `+0x20`, puts the low byte of context `+0x12218` into both ref-mask values using the shuffle at `0x09AB2100`, and caches the full context dword at `+0x12288`. The shuffle preserves both masks and the operation value. Dirty bit 25 tracks the reference independently of the depth/stencil ID at `+0x1221E`. The register-level reference is the low byte even though the full dword participates in dirty comparison.

| Verified source or consumer | Effect |
|---|---|
| Prepared target clear at `0x0198A12F/138` | Loads the stencil value from pending depth/stencil data at record `+0x70` with the selected entry offset, and sets context `+0x12218` on the stencil-enabled path. The chooser at `0x0198A16A..0x0198A1A9` selects `0x0E7693E0` with depth writes or `0x0E392A54` without them. |
| Deferred clear at `0x022EDD0D/1D` | Sets the reference from the pending stencil value before the draw, uses the corresponding stencil-enabled preset in `0x022EDD43..0x022EDD7E`, then restores the prior dword at `0x022EDDBC`. |
| Forward worker state preparation in `0x06F64CE4..0x06F651DA` | Sets the reference dword to `0xFF` separately from the default state ID. [Renderer TLS ownership](ps5-renderer-tls-owner.md) |
| Configuration builders at `0x0363D26C/0x0363D545` and `0x0363D868/0x0363D9B0` | Read `0x0E7691C0` and `0x0E7693E0`, respectively, to assemble configuration bundles. The ID reads identify fixed state. The consuming draw must still source its own reference. The first recipe has no direct startup publication. |

## Native continuation

At the engine boundary `[0x08543DD8,0x08543EA8)`, keep the verified four typed recipes on the same renderer owner as the depth-only defaults. Use a fixed array with explicit role or ordinal, one face description copied to both Vulkan faces, and ordinary Vulkan depth/stencil state. Keep reference out of the pipeline key and use dynamic stencil reference for both faces at the consuming draw. Compile or resolve pipelines only when the pass has a compatible depth/stencil attachment and a real pipeline description. In a verified full-area clear, use a stencil-aspect clear with the caller's value and independently select the depth aspect. Preserve raster coverage and ordering for other cases.

The preset IDs and retained cache references are CPU bookkeeping. Stencil testing can change which fragments survive and what is written to attachments. These keys supply no shader export enable or shader input. The verified ordinary Clear program has no Z/stencil export. A later pass that actually exports a stencil test or operation value needs its own shader and pipeline validation, separately from these fixed recipes. [Clear shader and pass evidence](ps5-default-clear-pipelines.md)

On the current native path, require the same owner and the completed depth-only stage. Reject missing or duplicate publication before making the stage visible. A native fixed-array publication needs no heap allocation or inter-thread access. The original interner can retain an entry on a hit and can trap or fault on a failed allocation. Preserve a terminal failure edge and keep legacy titles' ID consumers behind guards until translated. A successful stencil publication can stop at `0x08543EA8` (PE RVA `0x08553EA8`) before the first raster lock acquisition. The retail raster successor expects RDI/R14 for the lock and existing stack recipe bytes. It needs its own native producer or reconstructed prerequisites.

## Byte verification

Read original `_decomp/ps5-retail/eboot.elf` (SHA-256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`) using program headers and stock `target/ps5-boot-current/retail.exe` (SHA-256 `f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4`) using PE sections. Code uses ELF file offset VA `+0x4000`, original SELF offset VA `+0x485D0`, and PE RVA VA `+0x10000`. The AnyPS5 indexed and checked-out revision is `184c5100c16702818cf09639a47ff1b17024943a`.

| ELF window, end exclusive | ELF and PE result |
|---|---|
| `0x08543DD8..0x08543EA8` | 208 bytes identical, digest `715f36e96aadbde3d5bfb1ebc9d45ae92badca77555add9dc48391d560284668`. Entry starts `41 88 47 02`. Four calls encode `e8 68 06 9f fa / e8 46 06 9f fa / e8 07 06 9f fa / e8 de 05 9f fa`. |
| `0x02F3473D..0x02F3491E` | 481 bytes identical, digest `ae1104f760c1c97718a21cd96a86341856f46d46069c93d076f257e1e9f5359f`. |
| `0x00129FD8..0x0012A01A` | 66 bytes identical, digest `79f5bb6573b93c40cbd1ee213a644aa307f2f5658f9dd12da848b9c7e89e8fe4`. Shuffle constant at `0x09AB2100` also matches. |

Canonical IDA handoff aliases are `PrewarmStencilDepthPresets` at `0x08543DD8`, `StencilNotEqualReadOnlyPresetId` at `0x0E7691C0`, `DepthAndStencilReplacePresetId` at `0x0E7693E0`, `StencilReplacePresetId` at `0x0E392A54`, and `ApplyStencilReferenceToBothFaces` at `0x00129FE6`. Preserve existing meaningful names. The report uses static evidence and leaves runtime branch selection and canonical annotation to their owners.
