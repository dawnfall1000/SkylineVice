# IDA wave 2: queued names not in `ps5_wave2_findings.py` (cap 80 addresses)

ELF VAs. Source handoffs are in `target/`. Roles are the handoffs' proposals; most are static inference. Fold into wave 3 with original-byte guards (first six ELF bytes at the site; RIP-relative reference for data).

## Code
| VA | Proposed name | Source |
|---|---|---|
| 0012A7E8 / 0012A3F1 | ConsumeRetailPendingDrawViewport / ...Scissor (already exist; add ctx field comments) | handoff-menu-providers |
| 01A239E2 | comment only: "HAL effect cache [HAL+1230][row]" | handoff-menu-providers |
| 06F684C0 etc. | (hair, already wave 1) | - |
| 0134F963 / 0022A626 | writer / clear of [ctx+0x12198] (billboard count readers not enumerated) | handoff-billboard-readers |
| 02524170 / 02523E90 / 02524220 | WarmRetailGraphicsRecipeTechnique / WarmBillboardRecipeTechniques / ...Tail | handoff-billboard-readers |
| 063487D0 | TranslateBillboardDrawRecord (inference) | handoff-billboard-readers |
| 0699D430 | RetireBillboardBanksAndParamBlock | handoff-billboard-readers |
| 0135A317 / 0135A68E / 0135A98E / 0135A9A2 / 0135AA4E | allocator Allocate / OOM diagnostic / Owns / Free / Owns-in-list | handoff-billboard-readers |
| 01BC5054 / 01BC50A5 | CreateAmbientIndirectArgsRoot / ...View | handoff-ambient-classify |
| 03C62300 | AmbientMapSemanticsInit | handoff-ambient-compute |
| 00137427 / 00137639 | ClassifySharedCameraOriginInputs / PublishCameraDerivedOriginBlock | handoff-ambient-classify |
| 031845C3 | WriteAmbientUniformWidth | handoff-ambient-classify |
| 06547443 | InternFrameBoundsSemantic | handoff-ambient-classify |
| 0132577C / 0132579A | ConvertFrameClassifyZBounds; 01325883 / 01325962 WriteFrameClassifyZBound0/1 | handoff-ambient-classify |
| 02D759CC | ReadAmbientArgsViewAccess | handoff-ambient-classify |
| 0354CB3B / 0354CD21 / 037455E8 | BC access bookkeeping call sites (rdx=BC root, r8=0x99/0x98) | handoff-row181-terrain4 |
| 0643DDB1 / 0643DCDB / 0643E7A3 | TerrainExternalShellPublished / AtlasPublishAfterBacking / AtlasRetireBeforeDestroy | handoff-row181-terrain3/4 |
| 0135512E / 014C9D40 / 03CF2A30 / 03CF2A40 / 04192787 / 069A0199 | RiverTileCpuUploadCopy / BuildHalfFloatLutBuffers / GetTileFootprintBytes / CopyTileCpuDataToGpuTiled / PublishRiverTileNative / RetireRiverTileNative | handoff-row181-river-2 |
| 0449DA40 | RunRetailModeTwoCameraListStartupWorker | handoff-row180-c26-readers |
| 019886B8 / 01A21269 / 0318D6AF / 0645A530 | FrameWorkerGuestGraphicsContext / PreparedBatchHalGraphicsContext / InitialFrameGraphicsContextForCopy / MirrorGraphicsClearWorkerContext | handoff-reader-deferred-2 |
| 01A206D7 / 01A20BC4 | StageRetailScaleformClipRows2D / ...TexgenRows2D | handoff-sf-publish |
| 038667D4/0386686A/03866900/0386681F/038668B5/03866946 | sampler slot labels (nearest 0-2, linear 3-5) | handoff-sf-publish |
| 0050CB8E / 01A1FA70 | ctx reset arm / affine reader of ctx +0x2A0..+0x2BC | handoff-ui-restore-2 |
| 018E5027, 018E47B4, 018E4816, 018E47ED, 018E488A, 018E44DF, 018E45CC, 052520A1, 05252171, 0525227D, 052521D5 | ordered-walker/fade-fallback stops (range, dirty clears, restore, push, bind) | handoff-ui-composite |
| 00513FC3 / 01A1FFA0 | CallScaleformHalDrawPrimitive / HAL draw (ordinary ring) | handoff-sf-publish |
| 04238217 / 04238280 / 042385FF / 04237433 / 04238767 / 04238A8A | scene group producers behind the five retire stops | handoff-survey-stops3-7 |
| 040A789D..040A78B8 | B2-B5 fixed-hash setup (hash 625DE99A) | handoff-refusals-r3 |
| 08530C20 / 0852FF57 | planner descriptor rebinding (unimplemented, named in Rust error text) | handoff-survey-stop1 |
| 01A1E5E0 + vtables A3E60E0 / A3E64A0 (slots +0x118 -> 01A1E6E0 / 08EE8340, +0xD0 -> 01A1E6F0 / 00011550) | frame cleanup targets | handoff-frame-cleanup |

## Data and structure comments
| VA | Proposed | Source |
|---|---|---|
| 0E389002 / 0E385E9A / 0E384CFC | g_colorStateKeyTable (id*0x44) / g_depthStencilKeyTable (id*0x18) / g_rasterKeyTable (id*0x10, inferred); odd addresses, mid-item risk | handoff-menu-providers |
| 0E7C1A30 | g_identityTransformRows2x4 (init 051B3250) | handoff-ui-restore-2 |
| 09EAAFD0 | recipe pair table, index 9 = (145,101) | handoff-ui-restore-2 |
| 0BF2AF40 / 0BF2AF84 / 0BDB7AE3 | billboard instances / g_billboardCount / g_rendererAccelerationBuildEnabled (inferences; check VA vs PE-offset convention first) | handoff-billboard-readers |
| 0BF1A400 / 0BF1A408 | packed-target writable companion globals | handoff-refusals-r3 |
| D0B5510/18/20/38/40, B3EDC90, D0B55D6/D4/B2 | ambient list/args/output cells, classifier table, semantic words (confirm VA width: handoff prints 7 digits) | handoff-ambient-compute |
| C036A94 / C036980 / C036978 / E773DF8 / E773E04 | frame-bounds semantic and classify z-bounds cells (7 digits, confirm) | handoff-ambient-classify |
| 0E7BBBB3, 0E384158, 0BF1A5B8, 0BF1A5C0, 0E7BBB68, 0E7BB968 | ordered UI source/array cells | handoff-ui-hdr, ui-composite |
| 0AF0AD7C / 0AF0AD78 / 0AF0AD80 | fade gate/color/blend id cells | handoff-ui-composite |
| 0C36BA28 / 0C36C2D0 | TerrainAtlasBacking / TerrainPagedImageOwner | handoff-row181-terrain3 |
| ctx fields | +121D0..+123C8 draw state, +121D8, +1222D, +124C8, +49064, +49068, +6200/+7080, +5540, +1E690 (structure comments) | menu-providers, reader-draws |
| AmbientSky payloads / SRT slots | not addressable (payload identities, not ELF VAs) | handoff-ambient-sky |
