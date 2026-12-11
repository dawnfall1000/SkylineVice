# PO20 selected depth: access and initialization contract

## Disposition

**The selected CS935 (unequal-extent) B-DEPTH-INIT static prerequisite is resolved by an exact scalar-format lowering, not by an invented prior clear.** The equal-extent copy is a different branch and remains explicitly refused pending prerequisite **t_40b5380a**, created and linked to the output consumer. This does not claim both branches are already closed or assume which one the parent selects. The current unspecialized CS935 module remains unsafe on a fresh output: it really executes an `OpImageRead`. Its preservation read is introduced by the shared lowerer for absent G/B/A channels. The original title shader has no destination load. The production shared-shader delta belongs to **t_005990f5**; production recording belongs to **t_82a5ac51**. This document and the diagnostic modules do not install either one. Until both land and the current frame supplies the read-coverage/leases below, keep `RefuseOutput`.

Baseline: `7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542`; imported diagnostic `55a2471e85b2b4bf23342563a48fa7cd4be1e754` (local cherry-pick `3735b05b`). All CPU sites below are original ELF VAs. `data/receipt.json` pins the original ELF, seven freshly decoded spans, actual shader carrier/code, coherent lowerer and native-owner sources. The outer Hex-Rays export explicitly says the function was skipped; the relevant branch is recovered from the ELF, not presented as decompiled C.

## 1. Engine producer, selection and destinations

The selected depth event is the **reached** outer CFG segment `0384AE66..0384B602`, not a guessed loading-state sample and not all of PO20.

| Site | Original fact | Native obligation |
|---|---|---|
| `0384AE80/94` | `R12 = [[0BF1A428]+8]` | Source is the real scene reconstruction depth backing. |
| `0384AE87` | `R15 = [0BF0F138]` | Selected writable/plane view over destination, not an independent image. |
| `0384AE98/9F` | `R14 = [[0BF0F130]+8]` | Destination backing is the display-suffix depth root. |
| `0384AEA3..AEBB` | Render dimensions `D6FABB0/B4` compared with display dimensions `D6FF360/364` | Equal: original `0026A900` depth copy at `0384AFE4`. Unequal: compute path `0384B0A2`. Do not dispatch CS935 on the equal arm. |
| `0384B0B3..B0E1` | Output backing u16 width/height, shifted by wrapper mip selector, clamped to at least 1, become two u32 constants; remaining two words zero | Carry original selected normalized view extent; require constants equal the entire native destination extent. No independent viewport dimensions. |
| `0384B1C3..B221` | Semantic `319C667F`, 16-byte upload | Native ring allocation: `[W:u32,H:u32,0,0]`; immutable through all consumers. Only first 8 bytes are loaded by this shader. |
| `0384B26C..B2DA` | Semantic `D06BE418` receives `[source backing+28]` | Use actual native sampled depth view from that source generation. |
| `0384B323..B36F` | Semantic `C22275C3` receives `R15` | Logical scalar depth output. Native descriptor cannot be the existing D32 attachment. See section 4. |
| `0384B39A..B3C6` | Current postfx selector byte `0A91CCDA`, relative recipe 18, effect `BF0E708` | Join current mounted readiness to actual `postfx/PostFx/6E413D11/relative18`, not fixed ordinal alone. Reference stage is CS935, key `db0928cbb39a1194`. |
| `0384B4F0..B53D` | Ceil-divide backing width/height by 8; dispatch Z=1 | `[(W+7)/8,(H+7)/8,1]`, local size `[8,8,1]`, with coherent normalized range checks. |
| `0384B5A5..B5FD` | Declares root `BF0F130` subsequent access `8Fh` | Actual native compute->sample->depth-write->consumer dependencies; this CPU declaration is not GPU completion. |

`BF0E700==2` at B1A5/B24A/B302 gates the original semantic binding setup. It is not a guard around the eventual dispatch: the original instruction inventory still reaches B53D when a binding lookup is skipped. Do not convert a missing live mounted binding into a successful skipped depth event. The parent supplies the reached event plus current mount/selector readiness; an unavailable required binding is a refusal.

The prior diagnosis's PO20 table is a partition of several different operations. Completing this depth event does **not** make its other phase/list/material/fullscreen output events Recorded.

The post-dispatch tail is separately decoded through B602. B567/B590 branch to B99A, whose loop calls01315870 until its ring-state condition, then011F7180 and rejoins B596. This is original command-space/flush scheduling, not an earlier image-content writer and not a GPU fence. The native recorder retains accepted command segments through its real submission/completion owner rather than replaying that console state. The minimum-extent input is also verified: `03838AB2` broadcasts literal u16=1 and `03838ABB` saves it to RSP+140, before the B0D2 max operation; the seven-span receipt includes that producer and the literal address/value.

## 2. Source and destination creation versus content

### Source: scene depth `BF1A428`

Original `042385FF -> 01BC7E10`, `04238636 -> 01BCA250`, publication `0423866A -> BF1A428`. Coherent `startup_output.rs:2896..2959` adopts it as `SCENE_ATTACHMENTS[5]`, actual texfamily-owned **D32_SFLOAT_S8_UINT**, plain DEPTH-aspect sampled view, with the same native image/lease as its depth attachment. Engine record/backing and view are not Rust tokens.

Required source content is the **actual selected frame's** scene-depth producer result, with initialized coverage of the mip-0 gather footprint (conservatively the whole source depth plane), producer-to-compute dependency and source generation lease. This artifact does not invent a scene-depth clear or claim that adopting attachment 5 executed one. The parent supplies the real world/list/phase producer and its coverage receipt (B-PHASE-LIST/B-LIVE-SELECTION). Missing content remains a refusal. Neither a source allocation nor a clear-value field is a receipt.

### Destination: display-suffix depth `BF0F130`

Original `03FD143E` writes descriptor bytes `01 28 FF 00` at descriptor+6: dimension1, **format28h**, channel/mip metadata. `03FD14A6 -> 0386A690`, key `00AE00A5`, first/last lifetime pass A5/AE. Equal extents use flags148h; unequal extents flags1C8h and option10h. Root publication `03FD14B3 -> BF0F130`; depth attachment alias `03FD14D9/DE -> BF0F140`. Unequal arm `03FD155C..15BA` constructs `BF0F138` over the same backing; equal arm removes it. Request seed at verified09AB0C60 is `[2,0,15,0]`; the format-bit test at03FD1586 takes03FD1862 for format28 and sets request byte+18h=1 before rejoining03FD15AD. Both the side branch and literal are retained. Decode the normalized native view, not the raw all-mips sentinel.

Coherent `startup_display_direct_suffix.rs:233..283` owns the root as **D32_SFLOAT**, sample count1, DEPTH range mip0/layer0 count1. Native image usage is exactly **SAMPLED|DEPTH_STENCIL_ATTACHMENT**. Attachment view is restricted to depth-attachment usage; sampled view is separate. There is **no storage view and no TRANSFER_DST usage**. `OwnedAttachment::create_with_view_usage` does not add either. `StartupClear::Depth(0)` is metadata only (the source explicitly says the real writer decides when to consume it).

Consequently these are invalid resolutions:
- treat creator allocation or the clear metadata as previous initialized content;
- bind D32 as a storage image or make an R32 color view of this non-mutable D32 image;
- simply annotate the existing SPIR-V write-only while it still contains the read;
- copy via a transfer destination without first changing the actual allocation's usage;
- initialize a replacement target and publish it as if it were the existing engine destination.

## 3. Actual ISA versus existing native accesses

Local archive member base SGD5 `0x40000`, effect postfx, technique hash `6E413D11`, relative18. Actual carrier SHA256 `3cee6d79877df50dd166ab6d072db77b9b810a79c54c81a4b712219f80a0206b`; extracted code SHA256 `c4196458c23185ccdcd439f0b030ca72bfdf30778ea89b970c3b04468b7cef9b` (448 bytes including metadata/padding; executable path ends after `s_endpgm` at9C).

| ISA PC | Meaning |
|---|---|
| `04/20` | Global y=`group.y*8+local.y`, x=`group.x*8+local.x`. |
| `0C/18` | Dereference USER2+40 constant pointer and load W,H. |
| `2C/30/34` | Narrow EXEC to `y<H && x<W`; empty wave exits to9C. |
| `38..6C` | Float32 normalized gather coordinates `(x+0.5)/W,(y+0.5)/H`, preserving reciprocal/multiply order. |
| `70` | Load both sampled source descriptor and destination descriptor from USER2. |
| `7C` | `image_gather4_lz`, source s[0:7], X/depth component, baked sampler `[146,16773120,83886080,0]` (clamp-to-edge in each axis, normalized; preserve its native decoded policy). |
| `88/90` | `v_max3_f32` then `v_max_f32` over the four gathered depth values. |
| `94` | `image_store`, destination s[8:15], **dmask1**, coords v[4:5], data v0. Only physical depth/X exists. |
| `9C` | End. No destination image load, atomic, or masked preservation operation exists on this executable path. |

Existing coherent lowering is freshly reproduced and **byte-identical** to the earlier diagnostic module: SHA256 `b5b47994eb1a47132d16cc39911f20fa38f44752fd413acac51c24a8c4207026`. `mem/spirv.rs:1133` emits `OpImageRead` whenever dmask!=F, except the existing R16ui special case. The selected module reads output at `%539`, extracts components1,2,3, combines new X with those old channels and stores. The image declaration is Unknown-format. Therefore the currently emitted read is real, even though its channels do not exist on the original scalar depth target. Allocation does not satisfy it.

## 4. Chosen implementation: scalar compute result + real depth publication

**One prescribed route, no target registry or owner edits:**

1. Recorder-local scratch `S`: native `R32_SFLOAT`, identity mapping, color aspect, 2D single mip/layer/sample, extent exactly W,H, **STORAGE|SAMPLED**, fully memory-backed. It is an intermediate of the selected producer, never an engine view identity, prior-content substitute or world/UI output.
2. Lower actual selected CS935 with `ReflectOptions.storage_formats["USER[2]+0x20"]=StorageImageFormat::R32Float` (new shared enum case). It writes S, not D32. Preserve original source, constants, sampler, all arithmetic and predicates.
3. Under the checked W,H/dispatch equality, each S pixel has exactly one active invocation and X is always stored. No discarded physical channels exist. Thus S needs **no prior initialization**. A zero clear would be invented work and would hide dispatch coverage defects.
4. After its actual successful dispatch, transition S from compute STORAGE_WRITE/GENERAL to fragment SAMPLED_READ/SHADER_READ_ONLY_OPTIMAL, with shader-write visibility. Retain the source/S/constants/readiness leases before recording.
5. Publish to the existing `BF0F130` root through its **existing depth attachment view** (BF0F140 role). Full-extent native depth-only draw. The reference source `depth_resolve.vert/.frag` is compiled and spirv-val checked, not installed. Vertex count3, firstVertex0, firstInstance0, instanceCount1; no title geometry/material. Fragment code performs integer-coordinate mip0 `texelFetch(S,ivec2(gl_FragCoord.xy),0).x` and assigns FragDepth, with no arithmetic, sampler, color output, discard or destination sampling.
6. Raster state: positive viewport `(0,0,W,H,0,1)`, exact full scissor/render area, sample count1/mask1, no culling/discard/depth bias/stencil/depth bounds/alpha-to-coverage/conditional rendering, shading rate1x1; depth test ON, write ON, compare ALWAYS. No EarlyFragmentTests execution mode. Depth attachment load **DONT_CARE**, store **STORE**, no stencil attachment and no color attachments. Every destination sample is overwritten; no previous destination LOAD coverage is required. Do not use the UI/compositor LOAD policy for this operation.
7. Check actual source producer's values are finite and within [0,1] (or supply a separately proved unrestricted-depth implementation). This is a semantic producer guarantee, **not a GPU readback**; never clamp arbitrary data to manufacture it. The original gather/max returns one of those depth values. Under that guarantee R32 float storage and D32 float depth publication preserve that scalar value without a new numeric conversion. Refuse when this source-domain guarantee is absent.
8. Depth view layout DEPTH_STENCIL_ATTACHMENT_OPTIMAL, dependency from previous uses to EARLY|LATE_FRAGMENT_TESTS/DEPTH_STENCIL_ATTACHMENT_WRITE; afterwards publish writer dependency to actual depth/sample consumers. S cannot alias any source/output subresource. A framebuffer LOAD is neither needed nor a legality workaround.

The format proof is physical: R32_SFLOAT has one 32-bit R component; image writes discard components absent from the format. Thus replacing discarded GBA values with zeros preserves every observable stored bit and removes the old read. D32 has one 32-bit depth component. The full-screen shader copies that scalar through FragDepth, not through an illegal storage view. Source finite[0,1] ensures the ordinary depth-clamp/range rules do not alter it. The helper is an implementation of this engine depth operation, not a second compositor.

## 5. Precise shared-shader delta (t_005990f5)

- Add typed R32f image-format selection in `reflect::StorageImageFormat` and storage declaration `mem/spirv.rs:337..354`. Enforce float, non-atomic, exact admitted image shape. Do not enable the dynamic R16_UINT array path for float.
- Track the storage format's **physical component mask** (R32f =1). On a store whose dmask covers all physical channels, construct the physical output without an old-image read. For this exact dmask1, emit vec4(newX,0,0,0). Retain EXEC/bounds checks. This is not permission to erase a genuine old-RGB preservation read on RGBA or a missing-X write.
- Keep actual selected source/body identity and format specialization in transform/pipeline cache identity. Require matching R32f descriptor view format/usage/range; never reinterpret an unspecialized Unknown module by host annotation.
- Derive selected access from the **emitted** specialized module: source sampled read, 16B constants read, S storage write; storage read count0. Do not just change a host access annotation. The sibling's candidate `SelectedCompute::from_mounted` conservatively requires initialization when the real program reports `storage_reads`; preserve that safety when integrating its actual reviewed version (candidate revision pinned below).
- Validate actual mounted-stage fixture lowering and author regressions for R32f dmask1/no-read, incorrect float/uint/atomic/format claims, partial RGBA masks, changed constants/dispatch, stale generation and descriptor mismatch. This task did not run tests; its original lower, diagnostic format/access experiment and helper modules passed external spirv-val.

## 6. Implementation-ready leased seam

Reuse the temporal worker's owned `PostFrame`/`TargetRef`/`PublicationKey`/`SegmentKey`/`ResourceAccess` vocabulary; its candidate ABI is not modified here. **These types are not present in this coherent baseline**: the cited candidate is `59d68f38597834dbd47e1823b7cc3ba822e2541b:crates/skylinevice-arena-host/src/post/native_post/frame_contract.rs`, blob `a9b7845ac9fccf05f647c491c4ed367e026d8d3c`, read from the consumer's duplicate cherry-pick `3e1c0f11c5317aa4014650f1fe57b2c92126bd07`. This is a proposed integration obligation, not a compiled ABI or a claim that the current task implements its safeguards. Output task can own a `DepthEventInputs` preparation object (name local, not a new shared ABI) with:

- reached original event identity + actual equal/unequal extent decision and mounted CS identity;
- source sampled TargetRef for `BF1A428`'s **default sampled DEPTH plane**, underlying source allocation generation, producer content coverage and finite[0,1] domain receipt;
- destination TargetRef roles sampled/attachment from one acquisition of `DisplaySuffixRoot` BF0F130 and its BF0F138/BF0F140 semantic joins; same backing/publication/native image/range, not three unrelated lookups;
- exact `[W,H,0,0]` retained constant publication and original baked sampler;
- frame-owned S allocation with its own generation, storage and sampled views of one coherent range;
- selected specialized compute/access fingerprint; helper shader/pipeline/fixed state; actual command-segment receipt and retained resource leases.

For compute S: `ResourceAccess(StorageWrite,requires_initialized=false)` is valid **only after** specialization proves no read and full footprint; the source is `SampledRead,true`, constants `UniformRead/StorageRead,true` according to actual emitted descriptor. After dispatch, record S full initialized coverage; resolve consumes S as `SampledRead,true` and records destination `AttachmentStore,false`. DONT_CARE is not a read. Publish full destination initialized coverage only after the resolve actually records in the ordered segment. `EventReceipt` alone is not a completed GPU fence and the current shared candidate has no magic content-proof bit: the output implementation must carry/validate coverage explicitly, not infer it from an allocation handle.

If compute succeeds but resolve fails, there is no destination initialization receipt; retain any accepted prefix leases and its source/scratch access state. Abort/withdraw only never-submitted suffix state. On resize/reload/device epoch change, withdraw publication and retry through the current owner; do not release an old source, S, D32 image or pipeline before its last accepted GPU consumer completes. Backing address equality alone never proves generation equality. Refuse before recording if atomic owner acquisition/coverage is unavailable.

**Equal-extents copy remains `RefuseOutput`.** It is a distinct event: preserve original depth-plane semantics and actual native source/destination usages. This scalar-format proof does not authorize an unsupported raw D32S8-to-D32 image copy, nor claim a copy implementation exists. Prerequisite **t_40b5380a** owns the original0026A900 copy-format/plane/range proof and has been linked to t_82a5ac51. A potential implementation is this same sampled-depth full-extent publication helper directly over source depth, but that is only a candidate until the original selected copy's exact format semantics are proved. No CS935 dispatch is introduced there. The parent must supply its real reached arm, never choose unequal extents to avoid this dependency.

B-PHASE-LIST, B-UI-INIT and B-LIVE-SELECTION remain explicit parent service inputs. No fake loading constants, prior mask, primary color, UI overlay or black/depth clear is supplied. This is not game integration or GPU acceptance.

## 7. Reproduction and checked limits

From the private worktree (native absolute cache path is intentional on Git Bash):

```
CARGO_TARGET_DIR='D:/SkylineVice/.worktrees/t_b326b207/target/static-build' cargo build -p sv-shader --features fxdb --bin sga_code --bin disasm --bin lower_all
python crates/skylinevice-arena-host/src/post/native_post/output_initialization_evidence/reproduce.py
```

`reproduce.py` hashes the actual source, decodes original ELF, freshly lowers only CS935, checks byte identity against diagnostic55a2471e, and performs a **diagnostic-only** SPIR-V edit: R32f declaration + dead GBA zeros, deleting only the preservation read/extracts and unused formatless capabilities. All coordinate/gather/max/EXEC/OOB instructions stay unchanged. It validates that module and compiles/validates both reference helper stages. No module is injected or exported as a production transformer. Payloads stay under ignored target. `data/build.log`, `data/run.log`, `data/receipt.json`, CPU spans and spec receipts are immutable handoff evidence.

Static result: original lower/spirv-val PASS; byte identity PASS; no-preservation diagnostic R32f module spirv-val PASS; native depth helper vertex+fragment compile/spirv-val PASS. No tests, GPU/window/title or shared cache ran. No canonical database write. Names/comments are queued only in `names-queue.tsv`. `file-manifest.json` hashes **canonical Git blob bytes** (LF-normalized), not a Windows CRLF checkout; verify with `git show COMMIT:path` or normalize line endings before comparing. Source fingerprints inside the receipt still hash the actual original input bytes, not normalized binary evidence.
