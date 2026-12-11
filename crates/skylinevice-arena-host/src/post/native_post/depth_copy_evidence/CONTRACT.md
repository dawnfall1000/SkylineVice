# PO20 equal-extent depth copy — original proof and native seam

## Disposition and pins

**The original selected operation is a full mip-0/layer-0 copy of the 32-bit depth lane, not a stencil copy. It uses unsigned bit-preserving image access, not floating-point arithmetic.** The exact original program is embedded `CS_CopySubresourceTex_1_Dst2d_Src2d`, table index120 / compute stage120. The combined depth/stencil program index124 is **not selected**.

The prescribed native implementation is the sibling's depth-only full-screen publication helper, directly sampling the existing scene DEPTH plane into the existing display-suffix depth attachment. **No CS935 dispatch or scratch image belongs on this equal-extent arm.** There is no destination preservation read or initialization prerequisite. Actual initialized source coverage, source value-domain, generation, owner and command-segment receipts are still mandatory parent inputs; this document does not supply or fabricate them. Keep `RefuseOutput` until the native recorder and those receipts exist.

Important correction: finite `[0,1]` alone is not a portable bit-copy receipt. For the unmodified helper, admit source values only with a producer guarantee of **positive normal binary32 in `(0,1]`, or positive zero**. Negative zero and subnormals need a further exact preservation proof; NaNs, infinities and out-of-range values are not admitted. Do not silently clamp or flush them. The original copies all depth bits, so claiming arbitrary-bit equivalence from a float helper would be wrong. This is a conservative native-correctness admission condition, not a claim that the actual scene has supplied it.

Runtime baseline: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`. Prior diagnostic: `55a2471e85b2b4bf23342563a48fa7cd4be1e754`, imported here as `7fc9c7f4`. Unequal-extent prerequisite consumed at immutable `3e63b08d` (`output_initialization_evidence/CONTRACT.md` and helper stages); this artifact does not amend that sibling's files. Original ELF SHA256 `8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a`. All addresses below are original ELF VAs. `data/receipt.json`, `data/embedded.json`, `data/program-join.tsv`, source receipts and whole-function assembly provide the replay inputs. No canonical database writes, implementation, tests, GPU/window/title work or runtime acceptance.

## 1. Selected predicate and record decoding

The event is the **reached** outer segment `0384AE66`; reachability is supplied by the parent, not inferred from a loading sample. `0384AE8E/AEA3` compare render width `[0D6FABB0]` with display width `[0D6FF360]`. `0384AEAF/AEB5` compare display height `[0D6FF364]` with render height `[0D6FABB4]`. Either mismatch jumps to `0384B0A2` (separate CS935 arm). Both equal select `0384AFE4 -> 0026A900`.

`0384AE80/94` load source backing `[[0BF1A428]+8]` into R12. `0384AE98/9F` load destination `[[0BF0F130]+8]` into R14. At the call RSI=`RSP+14C0` destination, RDX=`RSP+D90` source. The function's first argument is the old renderer context; its console body is **not** to run natively.

| Record offset | Both records at the call | Actual selected meaning |
|---|---|---|
| `+00:u32` | 0 | source kind is tested: not CPU upload kind1; destination kind0 is written but not independently tested here |
| `+08:u64` | destination/source backing | engine texture identity |
| `+10:u64` | 0 | buffer-address adjunct, unused by selected texture path |
| `+18:u64` | all ones | buffer byte-count sentinel, **not texture range/plane selection** |
| `+20/+24/+28:u32` | 0,0,0 | region origin |
| `+2C/+30/+34:u32` | 0,0,0 | equal-endpoint sentinel: use entire selected mip extent |
| `+38:u32` | 0 | **texture subresource selector0**, not `-1` |

This corrects the task's shorthand that called `+18=-1` the range. The original ELF reads the actual texture selector at `0026B1F3` (destination) and `0026B2D9` (source). `-1` would mean all mip/layer/plane subresources and a different loop; it is **not passed here**. With selector0, divisions at `B267..B2A6` and `B311..B345` yield mip0, layer0, plane0 and exactly one mip/layer iteration. Positive mip-count/layer metadata is required for these divisions; the selected original creators/native owners are single-layer 2D.

The all-zero endpoint comparison at `B474..B49C` produces full destination dimensions `max(1,u16(backing+38/3A)>>0)` and origin0 at `B49E..B4FC`. Source does the same at `B573..B5CB`. `B64C..B65E` requires the resulting widths/heights equal before proceeding. Native preparation must verify **both actual leased image/view extents** equal these positive full W,H and the parent render/display dimensions. Global dimension equality alone is insufficient if an owner was resized or replaced.

Original access declarations `0384AF17` source98h / `AF6C` destination99h, followed by source81h (`B039`) / destination8Fh (`B5F7`), bracket the copy. They are dependency intentions, not completed GPU fences or source-content receipts.

## 2. Format path — why only depth, and why bit preserving

1. `0026AD8B..ADB8` requires both backings texture type mask `0x1F80 == 0x980`. Destination format is backing byte`+3F` in BL, source format in R14B. For this event the original creators/native adoption establish destination engine`28h` (D32) and source engine`14h` (D32S8).
2. Neither format enters the compressed remap for70..99. `01342F90` cases20/40/41 (decimal) return the same `0x0000020400000016`: console format22 (`k32Float`), scalar X channel routing. **These decimal cases are engine14h/28h/29h.** Do not confuse decimal28 with engine28h.
3. The copy canonicalizes format22 using `09EC51A0 + 8*22`: qword `0x0000000700000004`. Its low32 layout class4 is <=60; `09EC5CB0[244+4]` is20. Thus both copy descriptors become console format20 (`k32UInt`), retaining the same 32-bit depth lane and routing. The qword numeric table and dword component table must not be read as byte tables. `data/tables.json` retains exact widths/values/hashes. Kyty's checked source `guest_gpu/gpu_defs.h` independently labels20 UInt and22 Float; the original returned literals/table reads are the primary proof.
4. `B67D..B6AC` chooses special dual-plane program4 only when **destination** is14h/76h **and source** is14h/76h. Destination28h takes `B6AE -> B6B9`: dword `09E8D0F4[28h-1] = 1`, minus1 => component-program0. Source14h's component count2 does **not** override that destination-controlled decision. This is the decisive stencil exclusion.
5. Each selected backing is dimension1 (2D), one layer, no array flag`backing+45.bit7`; `B3C1..B452` yields non-array flags0. Shape selection `B723..B792` computes destination shape4, source shape4, index=`25*4 + 5*4 + 0 = 120`. This mapping is conditional on the checked creator/owner shape; a different live shape is not silently normalized into this recipe.
6. Because program0 takes `B889`, `085365E0` is called once for destination descriptor at table+0 and once for source at table+32 (`B8C2/B8DA`). It clones the backing's main sampled descriptor (or encodes it from main storage base `backing+18`) and overrides **format/routing only**, with compressed shift0. It does not construct/fetch a stencil-plane descriptor. The special four-descriptor/128-byte path `B855` and secondary-plane builders `BA13/BB97` are not taken. Source depth and stencil are physically separate console planes; the selected shader has only the main depth descriptor.

### Dispatch enable and the original metadata suffix

The dispatch gate is pinned, not assumed: stage120's header qword`+28 = 38h` relocates relative to that field to header`+60`; `specials+10` is consequently header`+70`, dword **21h**. `0026BE43..BE6D` tests its bit0 (set) and passes the same modifier21h as fifth dispatch argument. `AgcCreateShader` relocates the header pointers in place, returns the header as the AGC shader object and does not change this special register. `data/isa-tail.json` records the header-relative join and actual modifier; pinned `libs/agc.cpp` / `graphics/shader/shader.h` corroborate the ABI. A replaced/corrupt/different program is not covered by this immutable stage proof.

There is a conditional toolkit suffix at `0026C0C2..C1AA`, including `C174 -> 08534F70`. It must not be silently ignored: it requires destination flags`[backing+0E]&40h`, **and** packed metadata-size field`u32(backing+5A)&3FFFFFE0h !=0`, and then metadata offset/size presence. For the selected destination creator the **size gate is zero**:

- `03FD144C` stores zero to descriptor word`+0B`; `03FD1448` sets byte`+0D=0` before the arm split's optional10h overwrite at1475 (equal arm retains0). Thus this D32 descriptor does not request the metadata plane. This is separate from its depth usage flags148h. The nonzero keyed factory key00AE00A5 takes `040D4180`, preserving148h without the unkeyed color factory's `|28h`; depth-layout flags20h is therefore clear and40h set.
- `01BCC370` copies descriptor bytes`+6..+13` to backing`+3E..+45` (`01BCC453`) and the first qword to`+38` (`01BCC457`); byte`backing+40` is the separately normalized tile-mode byte, not`+43` (descriptor+0B). The metadata-request bit at backing`+43.bit0` remains0.
- `01BCC4E0` passes backing`+38` to `00256670` on the depth-layout path. In `00256670`, the absent descriptor`+0B.bit0` bypasses metadata layout, leaves the internal no-metadata selector true, sets metadata-present byte0 and returns **third plane size output `*a6=0`**. Source14h's possible stencil/metadata does not change this destination-only layout call.
- `ConfigureRetailTextureBackingAndLayout` writes that third size into backing`+5A` shifted5 (`01BCCD55`), retaining only unrelated bits under maskC000001Fh. Therefore its eventual copy-suffix size mask3FFFFFE0h is0. `data/backing_layout.asm` and `metadata_layout.asm` retain the actual stores/gates; `00256670.c` and `01BCC4E0.c` retain data-flow names as secondary evidence.

Accordingly the selected original does **not** enter the toolkit pass; no unproved assertion about its general effect is needed. A different destination descriptor with metadata enabled is outside this recipe; do not extend the scalar proof to that branch by guessing that a draw is merely HTILE upkeep. The native root's allocation is independently free of console metadata and its driver owns any internal compression. This contract does not install a stock-body guard; it replaces the reached engine event under its matched creator/generation contract.

The original therefore reinterprets **one 32-bit depth word as UInt for a bit copy**. It does not copy packed D32S8 bytes, convert a depth value numerically to integer, combine stencil bits, gather/filter, linearize/reverse depth or rescale. The correct native abstraction is scalar depth preservation; reusing the original console UInt view on a Vulkan D32 allocation would be illegal.

## 3. Exact embedded program and complete executable

`0394A270..A29F` registers the embedded serialized **Sh** effect at`0AAFC0E0`, length144517; it is not the mounted postfx SGD5 member. Effect SHA256 `64bdc14f70c1542148ffcbdd13e34fef76e7be256379d8c122829f7c77501899`. Original loader `0851E830` reads six stage families, then state tables, technique words, 24-byte pass records and names. For an embedded Sh stage `08512C90` receives `a5=0`: no mounted-SGD5 stage-key qword is serialized between wrapper and144-byte metadata. `parse_embedded.py` follows those exact boundaries and joins **all125** technique records; it preserves the five-byte file trailer as uninterpreted, not a shader or selection input.

The initializer loop `0394A2A7..A2FA` uses technique index i, extracts first-pass `(word>>15)&1FF`, reads pass byte5 as **one-based** compute ordinal, and publishes to `g_copySubresourceTexturePrograms[i]` (`0E3BDE30`). At i120: technique word`013C13B5`, first-pass120, pass byte5=121 -> serialized compute stage120 (`CS_CopySubresourceTex_1_Dst2d_Src2d_b61d65bc_Wrapped`). Wrapper offset119767 relative to embedded effect; wrapper/code hashes in `data/embedded.json`. Code SHA256 `2ddf2ca40737f90dce18fb33366d4b262561aeb78fff620db0f9ea522d57e6a2`. Stage header registers prove local size8x8x1.

| Shader PC | Executed operation |
|---|---|
| `00` | instruction prefetch |
| `04/0C` | x/y = group.x/y*8 + local.x/y |
| `14/20` | v2=source mip(s7)=0; v6=destination mip(s6)=0 |
| `18` | load16 descriptor dwords from s[0:1]: destination s8..15, source s16..23 |
| `24/28` | source coordinates v0/v1 = source origin(s4/s5=0)+x/y |
| `2C/30` | destination coordinates v4/v5 = destination origin(s2/s3=0)+x/y |
| `34` | wait for scalar descriptors |
| `38` | `image_load_mip`, dmaskX, source s16..23, coords v0,v1,v2, result v0 |
| `40` | wait for source image result |
| `44` | `image_store_mip`, dmaskX, destination s8..15, coords v4,v5,v6, data **the same v0** |
| `4C` | `s_endpgm` |

There is **one source image load and one destination image store**, no destination load, stencil descriptor, FP operation, branch, discard, blend or accumulation. Each in-bounds output texel has exactly one invocation with matching source coordinate; original rounded-workgroup overhang cannot write valid destination texels outside its extent. Native helper need only cover the valid W*H samples.

Decoder limit recorded, not hidden: baseline `sv-shader disasm` stops at44 because `optab_ext.inc` omits MIMG opcode09 (`image_store_mip`); its successful exit **does not mean full decode**. `data/selected-isa.txt` is this partial tool output. The tail44..50 is independently decoded from raw words using vendored Kyty `ImageOps.cpp` opcode09 and its operand bitfields; `data/isa-tail.json` pins that source and the actual tail, including EOP. No production lowerer fix or installed original-shader lowering is required for the native helper. Combined DS program124 is retained only as an unselected contrast, not an admitted fallback.

## 4. Native owner, format and range contract

| Role | Existing native owner / selected view | Format and usage | Exact range |
|---|---|---|---|
| Source | `SCENE_ATTACHMENTS[5]`, adoption`0423863B`, engine publication`BF1A428`; backing embedded sampled record `[backing+28]` | `D32_SFLOAT_S8_UINT`; plain identity DEPTH sampled view. Actual image **and effective view** must have SAMPLED. No stencil view is consumed. | baseMip0/count1, baseLayer0/count1, samples1, W,H |
| Destination | `DisplaySuffixRoot` acquired through `display_suffix_root(image,BF0F130)`; depth alias role`BF0F140` | `D32_SFLOAT`; actual image SAMPLED\|DEPTH_STENCIL_ATTACHMENT only. `views().attachment`/`depth_alias()` is restricted depth-attachment usage. `views().sampled` remains for later consumers. | DEPTH, mip0/count1, layer0/count1, samples1, W,H |

Native-source evidence: baseline `startup_output.rs:2896..2959` acquires both views from texfamily and verifies same native image, identity mapping and DEPTH-only sampled aspect. Destination `post/startup_display_direct_suffix.rs:212..283` allocates format28h D32, sampled+depth-attachment, no STORAGE/TRANSFER_DST and no mutable R32 alias. `StartupClear::Depth(0)` is metadata, not content.

Parent must acquire the selected engine backing, native image, views, allocation generation, current device epoch and keep-alive **coherently**. Holding the root Arc alone does not establish a monotonic same-address publication token; the parent PostFrame service must supply it. Match source and destination against the reached event's exact engine identities. Retain the source owner and destination root Arc on the real command segment until its accepted GPU consumers complete. Images/memory ranges must not alias each other. Do not add a target registry, replace the destination root or route through a color compositor.

## 5. Implementation-ready recorder sequence

1. Prepare all source/destination/mount-independent helper/pipeline/domain/coverage leases before recording. Refuse missing initialized **entire source mip0 DEPTH rectangle**, stale generation/epoch, wrong format/effective usage/range, samples!=1, alias, extent mismatch, wrong event or absent value-domain receipt. Do not dispatch CS935 to evade the equal-arm proof.
2. Source RAW: publish its actual last producer's writes to FRAGMENT_SHADER / SHADER_SAMPLED_READ. Use the existing resource tracker and a compatible DEPTH_STENCIL_READ_ONLY_OPTIMAL/SHADER_READ_ONLY_OPTIMAL layout as required by that owned view and device features. Without separate-depth-stencil-layout support, coordinate the **combined** source image's layout transition with live stencil uses; dependency bookkeeping may cover stencil even though this operation does not read stencil content. No fabricated clear, invented producer, loading image or readback.
3. Destination: wait/order previous readers/writers and transition its DEPTH range to DEPTH_STENCIL_ATTACHMENT_OPTIMAL. Use the existing D32 attachment view. Dynamic rendering/render pass: no colors, no stencil attachment; depth load DONT_CARE, store STORE. No prior destination content is consumed. On a retained same image, DONT_CARE does not remove synchronization obligations to earlier uses.
4. Use the immutable sibling VS/FS helpers from`3e63b08d`. FS is `texelFetch(texture2D,ivec2(gl_FragCoord.xy),0).x -> FragDepth` with no sampler, data arithmetic or destination access. Descriptor is sampled-float 2D bound to the source **DEPTH** view, not UInt/R32 storage, combined depth-stencil aspect, comparison sampler or normalized filter. Cache pipeline by actual device epoch and exact stage/fixed-state/attachment shape, not title backing address.
5. Draw triangle-list3 vertices, firstVertex0, firstInstance0, instanceCount1. Positive viewport(0,0,W,H,0,1), exact full scissor/render area, sample count1/mask1, shading rate1x1; disable cull/rasterizer discard/depth bias/stencil/depth bounds/alpha-to-coverage/conditional rendering. Depth test ON, write ON, compare ALWAYS. No EarlyFragmentTests execution mode, color output, discard or inherited title fixed state. Every destination sample is overwritten; no source-destination Y flip or half-texel transform.
6. **Domain qualification:** no floating-point data arithmetic is introduced, and normal positive binary32 or+0 values are representable unchanged by the source D32 fetch and destination D32 write. Viewport0..1 leaves this domain unchanged. The originalUInt bit-copy is equivalent on this admitted domain. A mere `isfinite && 0<=z<=1` assertion admits subnormals/-0 and is insufficient for arbitrary-bit portability. The source producer service must certify the stronger domain, without an extra GPU readback; otherwise retain refusal. Supporting additional values requires proof of image-fetch/depth-write as well as shader preservation, not merely enabling a floating-point execution mode.
7. On actual successful recording, publish full W*H destination DEPTH initialized coverage tied to its exact allocation/view generation and accepted command segment. Downstream reads get depth-write -> actual sampled/depth-reader dependencies. Source `SampledRead` requiresInitialized=true; destination `AttachmentStore` requiresInitialized=false; prior destination read set is empty. Record-time success is **not** GPU completion.
8. Prepare failures publish nothing. If a command prefix was accepted before a suffix failure, retain its accesses/leases and do not roll back accepted state. Resize/reload/replacement/device changes withdraw the stale destination event; completion owns retirement. No marking PO20's other operations Recorded because this one succeeds.

The sibling `frame_contract.rs` ABI is not present in the coherent baseline; `59d68f38`/consumer cherry-pick`3e1c0f11` remains a candidate, not an integration claim. Reuse its reviewed TargetRef/PublicationKey/SegmentKey/ResourceAccess/EventReceipt vocabulary when the owner publishes it. Required local output-event preparation fields: reached0384AFE4 identity, parent render/display extents, atomic source/destination publications+leases, full source initialization and stronger domain receipts, selected range W/H, immutable helper/fixed-state identity, real command segment and dependency owner. No shared ABI edits are made here.

## 6. Required integration checks (authored expectations; NOT executed)

- Equal positive extents + exact owners/domain/coverage: record the direct depth-only draw and full destination coverage; no CS935/scratch/clear/copy command/destination read.
- Width mismatch or height mismatch: select the sibling unequal arm; do not treat as equal copy or a successful no-op.
- Nonzero stencil source with unchanged depth: no stencil descriptor/read/write; output depth unchanged by stencil.
- Full-screen sample matching for corners/interior/odd W,H: same integer coordinates, no flip/filter, complete valid output, no imported rounded overhang needed.
- Source allocation with no producer-content receipt, partial coverage, stale generation, wrong role/aspect/usage, wrong extent, sample count, alias: refuse before publication.
- +0, positive normal and1: admitted by the producer-domain proof; negative zero, subnormal, NaN, infinity, negative or>1: refuse absent a separately proved route. This is not a sampled hardware result.
- Destination uninitialized: DONT_CARE/STORE succeeds without a prior load; poisoned/missing destination old contents must not be read. Wrong destination usage is refusal, not an implicit creation-flag change.
- Accepted-prefix failure/resize/reload: no false initialization or premature retirement; sampled downstream read waits for the actual recorded depth writer.

## 7. Verification and limitations

`recover.py` hashes the actual original ELF and decodes complete whole-instruction ranges; `parse_embedded.py` joins actual serialized techniques/passes/stages rather than selecting by a shader-name substring. `finalize.py` records source pins, exact manual ISA tail, shader-header local sizes, official spec receipts, helper compile/spirv-val output and file manifest. Private `cargo build -p sv-shader --features fxdb --bin disasm` passed. No test binaries or GPU/window/title processes ran. The helper is a diagnostic/native-route reference, not a production recorder; no general-purpose copy primitive implementation or arbitrary-bit Float-depth equivalence is claimed.

Names/comments are queued only in `names-queue.tsv`; existing meaningful names must be preserved. Canonical application/export belongs to its designated writer. The missing general MIMG09 decoder entry is recorded as a tool limitation, not permission to mislabel partial output as complete. No new prerequisite is necessary for this event's native helper: runtime source provenance/domain and leased services are explicit parent inputs, production recording is the already-linked output child.
