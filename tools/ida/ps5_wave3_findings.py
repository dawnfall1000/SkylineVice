"""Byte-guarded ELF-VA findings: wave 3 (survey r3b/r3c stops, row 180-183, terrain5, UI restore, scheduler, menu witness sites).

Headless arguments: apply|verify <exact-db.i64> <apply-receipt.json>.
Rows come from the handoffs written after wave 2 (target/handoff-survey-stop-r3b-4a.md,
handoff-row180-next.md, handoff-row181-terrain5.md, handoff-ui-restore-3.md, handoff-ui-batches-2.md,
handoff-row183-segment.md, handoff-row-completion.md, handoff-blocked-jobs.md, handoff-stall-diagnosis.md,
handoff-menu-milestone.md, handoff-ambient-wire.md, target/census/pending-rows-status.md) plus the
wave 2 remainder (tools/ida/ps5_wave2_remaining.md). Every code row is guarded by the first six
original bytes in the ELF and the IDA database; every data row by a byte-backed RIP-relative
reference in the ELF (zero-fill globals must have no file backing in IDA; file-backed tables must
map to ELF offset VA+0x4000). Roles marked 'Static inference' or 'Candidate role' are inferences,
not witnessed edges; 'Observed in boot' rows name sites a boot actually stopped at; 'Witness site'
rows are static addresses of cdb witnesses whose reach is not observed.

Policy (same as waves 1c and 2): a dummy or absent name is set. An existing name is preserved and the
role is recorded as a repeatable-comment alias. Name collisions, existing-name conflicts and
mid-instruction (tail) addresses are listed in the apply receipt; tails get the comment on the
item head with a '+off' prefix and are never renamed. Addresses already annotated by wave 2 only
gain new repeatable-comment lines. Apply checks the database digest before any change and saves
once; verify reopens the saved database, checks its digest and exact persisted state, and never
saves. The pinned database is the canonical retail.i64 after wave 2 (d85ec19e...).
"""

EXPECTED_DB_SHA256 = 'd85ec19e0a6a0d997cae8b3efe96d061f4e5da7472e3605806f59110ea4ffa34'
EXPECTED_SHA256 = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'

# (ELF VA, role, first six original bytes, evidence note)
WAVE3_CODE = (
    (0x01bcb387, 'AssertRetailTextureAliasPoolFreeListInt41', 'cd4131dbe91e',
     'Observed in boot. Survey r3b-survey4 stop: stock INT41 (cd41, PE 01BDB387) on worker row 180, hash 3E459916. It is the target of the jz at 01BCAE48 inside CreateRetailNormalizedTextureView (sampled path) and fires when texture alias pool free-list head [0E3BEC50] equals capacity [0E3BEC44]; the pool is never initialised (InitializeAgcDeviceState unported) so 0==0 holds on every stock pop. Survey chain returns are ELF+0x400000, not PE RVAs. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bcadb0, 'CreateRetailNormalizedTextureView', '554889e54157',
     'Static inference from stock code. Sampled-path inline view creator; pops the texture alias pool and encodes the console image descriptor (call 01BCAEC0 -> 08F251D0). Re-entered by the stock existing-backing arm of 01BC7E10, which is why a lane-1 existing root hit the assertion. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bcae48, 'CheckTextureAliasPoolFreeListHeadEqualsCapacity', '0f8439050000',
     'Static inference from stock code. jz to the INT41 assertion at 01BCB387 when [0E3BEC50] == [0E3BEC44] (free-list check). Pool never initialised so always taken on stock. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bcaec0, 'CallConsoleImageDescriptorEncoderForAliasSlot', 'e80ba3350785',
     'Static inference from stock code. Call of the console T# encoder 08F251D0 with the popped pool slot; caller-frame AV 01BCAEC5 after the skipped INT41 (rbx = 0). Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x08f251d0, 'EncodeConsoleImageDescriptor', '554889e54157',
     'Candidate role (inference). Candidate role: console T# encoder writing a 32-byte image descriptor into pool slot [rbx] (vmovups [rbx], dwords +4/+0xC, words like 0xA0000000, 0x1C0000000, 0xFFF). Stores at 08F2575A/6A/83/9A/B3 are the five fallout AVs after the INT41 skip. Native inline view keeps a token in +0x18 and never builds this descriptor. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x08f2575a, 'ConsoleImageDescriptorEncoderFirstPoolSlotStore', 'c5fc1103ba02',
     'Observed in boot. Observed in boot as fallout AV (rbx = 0) after skipping the INT41; first of five stores 08F2575A/6A/83/9A/B3 into pool slot [rbx]. Not independent evidence. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bc8254, 'CallCreateInlineSampledViewForColorTargetBacking', 'e8572b000049',
     'Static inference from stock code. Inline-view call inside CreateColorTargetBacking (+0x449; survey chain return 01BC8259). Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bc7e10, 'CreateOrReinitRetailTargetBackingExistingArm', '554889e54157',
     'Candidate role (inference). Candidate role: backing creation with an existing-backing arm (a11 != 0). Texfamily reinit_backing mirrors the arm for native backings: remember +70, release inline descriptor via 01BCBAB0(+40), zero +0x18, skip console storage/registry release, re-run Init CPU part 01BCC370, restore +70, re-describe inline view when flag 8 set. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bcbab0, 'ReleaseRetailInlineImageDescriptor', '554889e54157',
     'Candidate role (inference). Candidate role: releases the inline descriptor at backing +40 (token at +0x18). See handoff-chain-01bcbab0.md for the earlier chain check. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bcc370, 'InitializeTargetResourceRegistryEntry', '554889e54157',
     'Candidate role (inference). Candidate role: CPU part is re-run by texfamily write_entry_fields on reinit. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x01bc6540, 'CreateRetailColorTargetBacking', '554889e54157',
     'Static inference from stock code. Typed-grid and color-target backing creator (entry window of install_prim_texfamily); args key/index edi, descriptor [rdx], 16-byte flags in r8; key 0 = fresh root, non-zero = existing; 79 stock callers across C06-C09. Existing meaningful name, if any, is kept. Source: target/handoff-survey-stop-r3b-4a.md, target/handoff-row180-next.md.'),
    (0x04248f00, 'BuildC06IndirectLightingBankVolumes', '554889e54157',
     'Static inference from stock code. C06 indirect-lighting bank builder called once per lane from 02998C39. Builds a 3D R32_UINT volume via 01BC6540(key 0, existing=[0B3F2760], desc rbx+0x80, clear rbx+0xD0, flags 0x88): w=h=[0B3F05E0]>>2, depth=([0B3F05E4]>>2)*[0A90E338]; 8x8x40 at the stop. Second call format 0x3E at 04249B91 stores 0B3F2770. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x02998c39, 'CallC06BankBuilderPerLane', 'e8c2028b01b0',
     'Static inference from stock code. Per-lane call of 04248F00; lane 1 passes the lane-0 root as existing (mov rdx,[0B3F2760] at 04249A20). Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x04249a20, 'LoadLaneZeroVolumeRootAsExistingForLaneOne', '488b15398d1a',
     'Static inference from stock code. Lane 1 passes the lane-0 root [0B3F2760] as existing to 01BC6540. Texfamily used to replay stock for any existing != 0; fix is reinit_backing/root_reinit (root vtable A398DB8). Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x04249a93, 'CreateC06R32UintVolumeBacking', 'e8a8ca97fd48',
     'Static inference from stock code. Call of 01BC6540 for the 3D R32_UINT volume (format 0x2A, kind 3, mips 1); return word 04249A98 is the third survey chain return. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x04249b91, 'CreateC06SecondVolumeFormat3E', 'e8aac997fd48',
     'Static inference from stock code. Second 01BC6540 call (format 0x3E), result stored at 0B3F2770; return word 04249B96. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x062ed910, 'InitC06GridDimensionGlobals', '554889e54157',
     'Static inference from stock code. Initialises [0B3F05E0] = 0x2000000020; the slice count [0A90E338] = 5 is written at the end of the 04248F00 builder. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x03948fc0, 'RequireRetailRegisteredShaderEffect', '554889e54157',
     'Static declaration primitive; exact return/name and zero SIL, else replay 03948FC6. Original four header-only admissions re-proven, two publication-only additions proposed, 25 of the original 31 byte-stock calls remain stock. Source: target/handoff-row180-next.md, target/handoff-row180-effects2.md.'),
    (0x02992dcd, 'CallRequireEffectIm_Row180', 'e8ee61fb0048',
     "Static inference from stock code. Row-180 chain 064D68BD -> 02992DC0. Effect 'im'; scan result to 0A91C11A (+ semantic cell 0BF0BFB0); pointer cell 0BF0BFA0. Taint proof: pointer dereferenced only at +0xC80 (u32 technique-hash array) and +0xCF8 (u16 count). Source: target/handoff-row180-next.md."),
    (0x02996ee2, 'CallRequireEffectInstanceCulling_Row180', 'e8d920fb0048',
     "Static inference from stock code. Effect 'InstanceCulling'; scan to 0BF6EC50..54 bytes, pointer cell 0BF6EC48; chain 064D7FC1 -> 02996CE0. Source: target/handoff-row180-next.md."),
    (0x029981fd, 'CallRequireEffectDeferredCube_Row180', 'e8be0dfb0048',
     "Static inference from stock code. Effect 'deferred_cube'; scan to 0BEFBC3A/3B, pointer cell 0BEFBC20; chain 064D7EE7 -> 02F365B0 -> 029981F0. Source: target/handoff-row180-next.md."),
    (0x06480229, 'CallRequireEffectEntityCoarseVoxelization_Row180', 'e8928d4cfd48',
     "Static inference from stock code. Effect 'EntityCoarseVoxelization'; scan to 0BF0304C, pointer cell 0BF03040; chain 064D8299 -> 064801E0. Source: target/handoff-row180-next.md."),
    (0x021d14a0, 'DrainRetailStreamingCompletions', '554889e54157',
     'Static: preserve original streaming drain; filtered mode/category 0ABCEC34/38. Drain ledger classifies 311 direct AGC/driver endpoints; earlier effect chain is separate. Camera rollover through the stack-copy caller is infeasible. Source: target/handoff-row180-drain.md, target/handoff-row-completion.md.'),
    (0x064d31cf, 'CommitModeTwoGeometryClassZeroCategoryTwo', 'e8cce2cffb83',
     'Static: commits mode-two class-zero geometry, category 2, via 021D14A0 before CPU token resolve at 064D31F5. Preserve producer/lifetime order. Source: target/handoff-row180-drain.md.'),
    (0x03949a20, 'DeclareRetailPostDrainEffectBatch', '554889e55348',
     'Candidate role (inference). Candidate role: reached from 0252FCF0, contains 8 stock 03948FC0 calls at 03949B0E/23/38/4D/62/77/9E/B3 (+03949D52). Each needs a taint proof of post-call scans before the startup_row180_next SITES table grows. Source: target/handoff-row180-next.md.'),
    (0x0252fcf0, 'RunRetailPostDrainEffectInit', '554889e54156',
     'Candidate role (inference). Candidate role: post-drain init step at 064D3CA6..064D3CC9 leading to 03949A20. Source: target/handoff-row180-next.md.'),
    (0x03949b0e, 'CallDeclareDeferredVolumeRow180', 'e8adf4ffff48',
     'Static publication-only extension: writes 0B3EF9D8 at 03949B1C; existing group splice has precedence. Source: target/handoff-row180-effects2.md.'),
    (0x0252f389, 'DeclareRow180Effect_0252F389', 'e8329c410148',
     'Static ledger, stock/replay: weathering. +C68/+C78 at 0252F9A4/F9B5, 0252F9E6/F9F7, 0252FA4F/FA56, 0252FAA5/FAAC; RSI forwarded at 0252FA06 -> 0252DC90. 0252F8A4 -> 0299ADE0 leaves RCX live but is not the reason for rejection. Next: Weathering pass/root recipe at 0252F350; native technique→pass/parameter recipes, semantic publications and billboard frame readers of 0B3F4EB8. Source: target/handoff-row180-effects2.md.'),
    (0x0299ade0, 'LookupClassedFxdbSemanticId', '53c1e60485ff',
     'Static inference from stock code. FXDB semantic id lookup (about 100 calls inside the full-effect job 0654D070, ~30 in the weathering scan). Existing meaningful name kept. Source: target/handoff-row180-next.md, target/handoff-blocked-jobs.md.'),
    (0x0252fc30, 'StoreWeatheringSemanticIdsToCells', 'b8ffff3f0023',
     'Static: pointer lookup helper; callers store its pointers in 0B3F53F0..5428, distinct from 42 classed ids stored by the weathering body. Source: target/handoff-row180-weathering.md.'),
    (0x06325480, 'DeclareRetailSrDenoisingEffects', '554889e54157',
     'Candidate role (inference). Chain from 064D2A90; declaration calls at 0632554D and 06325562 (sr_denoising; scans 7E204E39, 147FE5A7 noted). Source: target/handoff-row180-next.md.'),
    (0x0386ad90, 'BuildRetailKeyedTextureTargetFamilyAtStartup', '554889e54157',
     'Candidate role (inference). Builder of the 0386A690 call family (386AE1C, 386AEAD, 386AF11, 386AF75, 386AFD5, 386B05D, 386B108, 386B16C) not in TEXTURE_RETURNS; admission contract unchecked. Source: target/handoff-row180-next.md.'),
    (0x064d5b79, 'CallC06BankFamilyBuilder', 'e8a2274cfce8',
     'Candidate role (inference). Row-180 C06 family call (14 stock 01BC6540 callers: 424912C..424AB2D). Contract: key/index edi, descriptor [rdx], flags block r8; audit as one 01BC6540 caller family. Source: target/handoff-row180-next.md.'),
    (0x064d5b7e, 'CallC07BankFamilyBuilder', 'e83d8ae2ffe8',
     'Candidate role (inference). Row-180 C07 family call (23 stock callers 62FF198..6301B4A). Source: target/handoff-row180-next.md.'),
    (0x064d5b83, 'CallC08BankFamilyBuilder', 'e8f8f8e4ffbf',
     'Candidate role (inference). Row-180 C08 family call (15 stock callers 6327028..63291C8); guarded by the C08 G3 trap at 06326E95. Source: target/handoff-row180-next.md.'),
    (0x064d68bd, 'CallC09BankFamilyBuilder', 'e88e8a05fce8',
     'Candidate role (inference). Row-180 C09 family (6 stock callers 41EA7E7..41EB0BD) and the 02992DC0 declaration chain. Source: target/handoff-row180-next.md.'),
    (0x064e8d00, 'RunRetailWeatheringStartupWorker', '554889e55350',
     'Static inference from stock code. Row 180 callback (hash 3E459916; depends on rows 109/110/179); body 064D2A90 mode 2 at 064E8D28, rejoin 064E8D2D; under mutex 0E3BDD50 064E8D35 decrements scope count 0E3BDD70; AL=1 ret at 064E8D4B, after which the counted worker clears the row and decrements S+0xB0. Existing name kept. Source: target/handoff-row180-next.md, target/census/pending-rows-status.md.'),
    (0x064e8d28, 'CallRow180BodyModeTwo', 'e8639dfeff48',
     'Static inference from stock code. Invokes the mode-2 body 064D2A90 for row 180. Source: target/census/pending-rows-status.md.'),
    (0x064e8d35, 'DecrementRendererScopeCountAfterRow180', 'ff0d3550ed07',
     'Static inference from stock code. Under mutex 0E3BDD50 decrements renderer-scope counter 0E3BDD70 (not a Vulkan fence label). Source: target/census/pending-rows-status.md.'),
    (0x03745ca4, 'TerrainCopyAtlasBlocksToBCPageWithCallback', 'e8574cb2fc44',
     'Static inference from stock code. Callback-present equivalent of 03745721: call 0026A900 (return 03745CA9) with rdi=TLS renderer ctx, rsi=rbp-0xb0 dst, rdx=rbp-0x70 src; installer retains the work-byte stores at 03745C9D. Installed by attach_ps5_row181_terrain_copy. Source: target/handoff-row181-terrain5.md.'),
    (0x03745721, 'TerrainCopyAtlasBlocksToBCPage', 'e8da51b2fcc5',
     'Static inference from stock code. Atlas-to-BC page copy via 0026A900 (return 03745726). Region +0 kind 0, +8 backing, +20 six box dwords; source from BA20 shell +18+8*mode (mode 1 = BA28 at +20), source box [0,0,0,66,66,1], destination BA08 box [264x,264y,0,264(x+1),264(y+1),1]; vkCmdCopyImage R32G32_UINT 66x66 -> BC1 264x264 (both 8 bytes per block/texel). Nonempty-loop gate 037455F4/F8 BA08 width >= 264. Existing name kept. Source: target/handoff-row181-terrain5.md.'),
    (0x03745390, 'RunTerrainWarmup', '554889e54157',
     'Candidate role (inference). Terrain warmup; calls 03745CE0 at 03745536; publishes phase 1 at 03745A91; outer function tail-jumps to 06445EB0. Source: target/handoff-row181-terrain5.md.'),
    (0x03745ce0, 'TerrainCompressAtlasToBC1Stage', '554889e54157',
     'Candidate role (inference). Selects the compression compute stage and writes an atlas alias through 03746167 -> 00920B80. Producer feeding the copy; remains stock, no native write receipt. Source: target/handoff-row181-terrain5.md.'),
    (0x03746167, 'CallRecordTerrainCompressionDispatch', 'e814aa1dfd4d',
     'Candidate role (inference). Call to 00920B80 recording the BC1 compression dispatch; production would publish the atlas layout here after recording the write. Source: target/handoff-row181-terrain5.md.'),
    (0x00920b80, 'RecordRetailComputeDispatch', '554889e54157',
     'Candidate role (inference). Candidate role: dispatch recorder used by the terrain compression (03746167), terrain virtual texture (0354A781) and indirection clear (0354D615). Stock GPU issue additionally depends on ctx+1E6A0 & 1. Source: target/handoff-row181-terrain5.md.'),
    (0x0354a0f0, 'UpdateTerrainVirtualTextureState', '554889e54157',
     'Candidate role (inference). Called from 011F50A5; with [C373100]==0 the cold arm calls warmup at 0354A300; later arm reaches the paged clear. Paged-image writer on the menu-capable terrain callback. Source: target/handoff-row181-terrain5.md.'),
    (0x011f5060, 'RunTerrainCallbackGatedByEnableByte', '803d9ae0170b',
     'Candidate role (inference). Checks enable byte [0C373101], then 011F50A5 -> 0354A0F0. Source: target/handoff-row181-terrain5.md.'),
    (0x0354a300, 'CallTerrainWarmupColdArm', 'e88bb01f0048',
     'Static inference from stock code. Cold arm calling the warmup when [C373100] == 0. Source: target/handoff-row181-terrain5.md.'),
    (0x0354a541, 'SelectTerrainPageTableSemanticSlot', '0fb7055e1de2',
     'Static inference from stock code. Nonzero u16 [C36C2A6] selects ctx+39C0+8*(semantic>>2); stock CPU pointer is exactly BA60; change sets ctx+20 |= 0x10 << (semantic&3). Keep the write and dirty logic. Source: target/handoff-row181-terrain5.md.'),
    (0x0354a781, 'RecordTerrainVirtualTextureDispatch', 'e8fa633dfd4c',
     'Static: terrain_virtual_texture variation 1; semantic C36C2A6 selects ctx+39C0+8*(id>>2), BA60 is raw storage (393216 bytes in fixture). Copy/lookup is not a recorded dispatch. Source: target/handoff-row181-terrain5.md.'),
    (0x0354d615, 'DispatchTerrainIndirectionClear', 'e866353dfd4c',
     'Static inference from stock code. Issues (W>>3, W>>3, M) groups through 00920B80 for terrain_indirection_texture variation 0 (CS_ClearIndirection, FXDB stage 2691; GFX10 image_store at shader offset 0x140). Needs per-mip storage views for lowering; 0354D6C6 clears the pending byte. Source: target/handoff-row181-terrain5.md.'),
    (0x0354d30e, 'GateTerrainIndirectionClearOnPendingByte', '803dabefe108',
     'Static inference from stock code. Gates on [C36C2C0] == 1, not job count; 0354B350..B35E jumps to 0354D2EF when job count [C36B91C] == 0. Source: target/handoff-row181-terrain5.md.'),
    (0x0354d41c, 'BindTerrainIndirectionMipIndices', '488d15b5eee1',
     'Static inference from stock code. Binds the six C36C2D8 indices as a constant; filled by 03DEB6D2..03DEB733 from the C2D0 per-mip vector. Source: target/handoff-row181-terrain5.md.'),
    (0x0354d465, 'SelectTerrainIndirectionVariationZero', '4c8b35a4eee1',
     'Static inference from stock code. Selects variation 0 of terrain_indirection_texture, registered from ELF string 09C5E069 and technique hash 0x29713f23 (FXDB indirection_update) at 02998160. Source: target/handoff-row181-terrain5.md.'),
    (0x02998130, 'RegisterTerrainIndirectionComputeEffect', '554889e5488d',
     'Static inference from stock code. Registers the terrain indirection effect (string 09C5E069, hash 29713F23, registration at 02998160). Source: target/handoff-row181-terrain5.md.'),
    (0x03deb838, 'MarkTerrainIndirectionClearPending', 'c605810a5808',
     'Static inference from stock code. Sets [C36C2C0] = 1 during terrain rebuild; the clear then runs on the normal arm without page jobs. Source: target/handoff-row181-terrain5.md.'),
    (0x03deb6d2, 'FillTerrainIndirectionMipDescriptorIndices', '488b0df70b58',
     'Static inference from stock code. Fills the six C36C2D8 indices from the C2D0 per-mip vector (03DEB6D2..03DEB733). Source: target/handoff-row181-terrain5.md.'),
    (0x0023f890, 'RecordImageAccessBookkeeping', '554889e54157',
     'Candidate role (inference). Access bookkeeping calls (do not write pixels); e.g. 0354CB3B / 0354CD21 / 037455E8 with rdx = BC root, r8 = 0x99/0x98. Source: target/handoff-row181-terrain5.md, tools/ida/ps5_wave2_remaining.md.'),
    (0x00514f10, 'UpdateRetailViewportMatrices', '554889e54156',
     'Static inference from stock code. Builds ctx matrices from renderer+0x1190..0x119C (viewport) and +0x116C/+0x1170: ctx +0x10/+0x20 (pixel to NDC, y-flip from renderer+0x58 bit 24), then 034668A0/08EE9590 fill +0x120..+0x15C, +0x1E0/+0x1F0. It does NOT write ctx +0x2A0. Source: target/handoff-ui-restore-3.md.'),
    (0x08ed15a0, 'SetRetailUiBlendMode', '39b70c020000',
     'Static: renderer+20C/+210/+211 = 1,1,1; renderer+9F02 is a u16 color-id table, idx=21 or 40 depending on renderer+1F8; writes ctx+12228. Source: target/handoff-ui-restore-3.md.'),
    (0x00513754, 'CallSetRetailUiBlendMode', 'e847de9b0849',
     'Static inference from stock code. Call 08ED15A0(renderer,1,1,1): blend mode 1,1,1. Source: target/handoff-ui-restore-3.md.'),
    (0x022edb90, 'ClearRetailBoundRenderTargets', '554889e54157',
     'Candidate role (inference). Candidate role: clear helper called with flags 255 (colour, 0,0,0) at the end of the 022ED9F0 clear path (flags&4==0, flags&1==0). Parameter order not decompiled. Source: target/handoff-ui-restore-3.md.'),
    (0x02f67160, 'AttachDepthToRetailTemporarySurfaceHolder', '4885ff0f84b6',
     'Candidate role (inference). Candidate role: attaches the depth created through manager vcall +0x40 to the holder when 02F66F80(a3=1) finds none. Source: target/handoff-ui-restore-3.md.'),
    (0x00514dfe, 'AcquireRetailTemporarySurfaceWithDepthArgs', 'ba0100000031',
     'Static inference from stock code. mov edx,1; xor ecx,ecx before the 02F66F80 call at 00514E2F: a3=1 means with depth (earlier colour-only assumption was wrong). Source: target/handoff-ui-restore-3.md.'),
    (0x0050cc44, 'CallBindRetailRenderTargetBackingClearPath', '4889df4489ca',
     'Static inference from stock code. Calls 022ED9F0(rdi, rsi, flags r9d=8, a4=r8); flags&4==0, &1==0 takes the clear path (bind colour 011EBD40, depth 011EB9D0, 00514F10, then 022EDB90(ctx,255,colour,0,0,0)); clear colour bytes zero (transparent). Source: target/handoff-ui-restore-3.md.'),
    (0x08d0920a, 'SetDefaultUiMaterialSelectorNine', 'be0900000048',
     'Static inference from stock code. Default selector 9 ([renderer+0x1220] < 0) = SF_BatchTexTG: material row 196, technique key 0x240C0775, HAL effect-cache index 1; FXDB effect scaleform_shaders_base1, technique 96, VS stage family 0 ordinal 92 (unlowered), PS family 1 ordinal 87 (same fragment program as SF_TexTG). 08D09255 calls 01A238B0. Source: target/handoff-ui-restore-3.md.'),
    (0x08d09255, 'CallApplyRetailUiMaterialSelection', 'e856a6d1f880',
     'Static inference from stock code. Call of 01A238B0 with the selector in ESI. Source: target/handoff-ui-restore-3.md.'),
    (0x01a238b0, 'ApplyRetailUiMaterialSelection', '554889e54157',
     'Static: selector 9 -> SF_BatchTexTG row 196, selector 10 -> SF_BatchTexTGCxform row 204. Renderer+2560 effect manager, +1230 effect array; effect+C68 technique words, +C70 24-byte state records, +C78 pass objects, +C80 technique keys, +CF8 u16 count. Source: target/handoff-ui-restore-3.md.'),
    (0x01a1fa70, 'ReadRetailCtxAffineBlockAndInvert', '554889e54157',
     'Static inference from stock code. Loads ctx +0x2A0/2A4/2A8/2AC and +0x2B0/2B4/2B8/2BC (2x4 matrix block A), forms det=[2B0]*[2A4]-[2B4]*[2A0], its inverse, scaled by renderer+0x1174/0x1178. Writer of ctx+0x2A0 not recovered (round 3): pop/push 0050C0F0/00510D00 do not save it; 00514F10, 034668A0, 00513F5E do not write it. Source: target/handoff-ui-restore-3.md.'),
    (0x00512b40, 'WalkRetailOrderedUiRecords', '554889e54157',
     'Candidate role (inference). Ordered UI view/viewport walk entry referred to by restore-3 as the walker before which the ordered UI view is set. Source: target/handoff-ui-restore-3.md.'),
    (0x005137f7, 'RetailUiRestoreOverrideFrontierUd2', '41ff91300200',
     'Witness site (static address, reach not observed). Focused UD2 frontier in the restore path (live admission stays off); logs the override index/table and both ctx blocks in the UI_RESTORE witness. Source: target/handoff-ui-restore-3.md.'),
    (0x005169c3, 'StoreUiBatchCacheEntryAndLinkAssociations', '48894e204885',
     'Static inference from stock code. Existing nonnull batch+20 goes to the class-1 recency update; on a hit unlinks an old association, writes batch+20=entry, links batch+10/+18 into entry +20/+28 and returns AL=1. The store alone is not a cache-ticket boundary. Source: target/handoff-ui-batches-2.md.'),
    (0x02fe2714, 'UiBatchCacheMissNewPayloadBranch', '498950204885',
     'Static inference from stock code. Miss branch of 02FE2440 (RDI cache owner, RSI HAL, RDX batch, RCX key view, R8D retry): 02FE26CB allocates/chooses the entry, result 3 = new payload, then stock vertex conversion 02FE28F3 and rebased UINT16 indices; AL!=0 does not prove a new payload was converted. Source: target/handoff-ui-batches-2.md.'),
    (0x02fe2440, 'AcquireOrCreateUiBatchCacheEntry', '554889e54157',
     'Candidate role (inference). Candidate role: called from 0051563F with RDI cache owner, RSI HAL, RDX batch, RCX key view, R8D retry flag. Source: target/handoff-ui-batches-2.md.'),
    (0x01a21290, 'ScaleformPostDrawCpuContinuation', '498b04244c8b',
     'Static inference from stock code. Separate CPU continuation 01A21290..01A213A5: frame local RBP-130 = HAL+9DD0, RBP-E0 = published cache entry; acquires HAL+9DD0+60, releases old cache +18, writes cache +18, class 2 promotion at 01A21362..390, advances the batch at 01A21394. Not prepare-time batch+20 publication. Source: target/handoff-ui-batches-2.md.'),
    (0x01a21362, 'PromoteScaleformBatchCacheEntryToClassTwo', 'c74648020000',
     'Static inference from stock code. Unlinks/debits the old class and inserts/credits class 2 (01A21362..390) before advancing the batch at 01A21394. Source: target/handoff-ui-batches-2.md.'),
    (0x01a2127b, 'ScaleformDrawContinuationAfterIndexedDraw', '4d8bbe182101',
     'Static inference from stock code. Reads the command header through R14=ctx -> ctx+12118; header & 0C000000 != 0 enters 01A21290; otherwise watermark/capacity compare, poll until (header & 0E000000)==02000000, then 011F7180(ctx,1) rollover. Existing wave-2 name kept. Source: target/handoff-ui-batches-2.md.'),
    (0x000b4d32, 'PublishNextPhysicalLane0DcbReceiptToRolloverSlot', '4889084c8bbe',
     'Static inference from stock code. Writes (last_lane0 + 1) & ((1<<56)-1) with the inherited lane tag through record+0xA8 and returns the slot credit via +0xA0. The +1 deliberately names the NEXT lane-0 submission that executes the chained/rewound segment, not the one being retired and not an aggregate ACB ticket. Source: target/handoff-row183-segment.md, target/handoff-row-completion.md.'),
    (0x000b44e0, 'SubmitRetailDcbRecordShared', '554889e54157',
     'Candidate role (inference). Candidate role: shared DCB record submitter entered from 011F7771; physical submit at 000B4911, issued-counter store 000B491A, EOP patch 000B4759/64; 000B46E5 DCB arm refuses nonempty raw spans. Source: target/handoff-row183-segment.md, target/handoff-row-completion.md.'),
    (0x011f7180, 'RetireRetailSharedContextWorkRollover', '554889e54157',
     'Static inference from stock code. Retires accumulated work of the shared context: +1E690 conditionally admits sorted 24-byte deferred ops from +12690 (011F7255/7282 -> 000227E0); preexisting DCB span ctx+12610..+12620, active record *[ctx+12170]; ring route 011F735E only for DCB bytes or record+68 != 0; wait at 011F753F. Source: target/handoff-row183-segment.md.'),
    (0x011f7529, 'LoadPriorRolloverSlotStamp', '488b83e09004',
     'Static inference from stock code. After a credit, i=u32[ctx+0x490D0] (011F7473), prior = [[ctx+0x490E0]+8*i] (011F7529/30); the producer of this slot value is 000B4D32 (not 0158DA20). Source: target/handoff-row-completion.md.'),
    (0x011f753f, 'WaitPriorRolloverSlotLabel', 'e87ce705ff4c',
     'Static inference from stock code. Passes the prior qword to 00255CC0 only if it is not -1; the staged native hook refuses unknown counters. No proved native camera segment to signal; keep the guard. Source: target/handoff-row-completion.md.'),
    (0x011f736b, 'RecordRolloverSlotAndCreditInDcbRecord', '498980a00000',
     'Static inference from stock code. Puts &ctx[0x490C8] and the slot pointer in the retiring DCB record +0xA0/+0xA8 (011F7386); 011F7771 -> 000B44E0 consumes it. Source: target/handoff-row-completion.md.'),
    (0x0196ad9f, 'ReleaseOldCameraBindingBackingBefore0x1E0Replacement', 'e8dcc388ff48',
     'Static inference from stock code. Call arising while releasing old backing of the 0x1E0 camera-constant binding (E3D1D12), before the replacement is registered at 0196ACB4/0196A8D6. Not the DCB segment being closed. Source: target/handoff-row183-segment.md.'),
    (0x0196ae60, 'ReleaseOldCameraBindingBackingBefore0x80Replacement', 'e81bc388ffc5',
     'Static inference from stock code. Same for the 0x80-byte camera transform cache binding (semantic word E3D1D10): prior backing must exist, block refcount reach zero and header/usage pressure pass; then 011F7180 rollover. Source: target/handoff-row183-segment.md.'),
    (0x0196a715, 'CheckCameraIdentityAgainstTlsActiveCamera', '4839b8e0ffff',
     'Static inference from stock code. 0196A715/71C: constructor camera (via 036DCE4F -> 01969FC0) must equal TLS[-0x20] and renderer context TLS[-0x28] must be non-null; mismatch goes to 0196A732 (stock CPU return). The FS access at 0196A70C is translated in the PE; the comparison is unchanged. Source: target/handoff-row183-segment.md.'),
    (0x01969fc0, 'ActivateRetailCameraConstants', '554889e54157',
     'Candidate role (inference). Candidate role: camera constants activation from the camera constructor path; publishes 0x80-byte cache from camera+240/+340 per context index and a 0x1E0-byte constant blob into E3D0920+0x1E0*contextIndex (0196A904..CC5); mode byte camera+716 chooses 0196A752 vs 0196AFD4. Source: target/handoff-row183-segment.md.'),
    (0x0196d630, 'SelectCameraMaskConstantsDefaultOrTransformed', '554889e54157',
     'Candidate role (inference). Called from 0196AD03; picks default vs transformed mask data (or skips on clean/equal masks); may publish a transient shader constant record via 0196DAF4 -> 00090520; its rollover at 0196D7D6 is a distinct branch. Source: target/handoff-row183-segment.md.'),
    (0x036dc7c0, 'CreateRetailCameraShellsForMode', '83ff200f8427',
     'Candidate role (inference). Mode-2 camera list creation (row 183 callback 0449DA49): old camera drain 036DC7D9 -> 036DC9E0, three 0x8B0 CPU shells, append, recompute aliases/selected index (019604F0), tail jump 036DC930. Source: target/handoff-row183-segment.md, target/census/pending-rows-status.md.'),
    (0x0449da40, 'RunRetailModeTwoCameraListStartupWorker', '554889e5bf02',
     'Static inference from stock code. Row 183 callback (hash 8512CC92): 0449DA49 -> 036DC7C0(2); AL=1 0449DA4E, ret 0449DA51. Stock CPU when the fresh camera is not the TLS-active camera. Existing name kept. Source: target/handoff-row183-segment.md, target/census/pending-rows-status.md.'),
    (0x019654b0, 'CopyCameraToLocalStackObjectAndEvaluate', '554889e54156',
     "Static inference from stock code. Copies 0x730 bytes from the selected source into its own stack object [rbp-0x750] (019654E8..F7) and calls 01963F50 with that object's address (01965527), not the source camera pointer; the local does not escape before the comparison at 01964807. Makes the static edge 01964ED6 -> 011F7180 infeasible via this caller for rows 180/181/189. Source: target/handoff-row-completion.md."),
    (0x01965527, 'CallEvaluateCameraWithPrivateStackCopy', 'e824eaffffc4',
     'Static inference from stock code. Passes the private stack camera copy to 01963F50; not an active TLS identity. Source: target/handoff-row-completion.md.'),
    (0x01963f50, 'EvaluateRetailCameraAgainstTlsActiveCamera', '554889e54157',
     'Candidate role (inference). Local camera math up to the test against TLS[-0x20] (01964807); returns at 01964844 when unequal; 01964ED6 -> 011F7180 only when equal. Source: target/handoff-row-completion.md.'),
    (0x0113d611, 'CallQuiesceRegularTransientHandoffFence', 'bb03000000b8',
     'Static inference from stock code. Staged skylinevice_quiesce_regular_transient_handoff fence before replaying mov ebx,3 and the stock 2->3 CAS at 0113D61B; the callback then waits for state zero (0113D629..655). Source: target/handoff-row-completion.md.'),
    (0x0113d61b, 'StockTransientHandoffStateTwoToThreeCas', 'f00fb11dcd17',
     'Static inference from stock code. Stock 2->3 CAS replayed after the native fence. Job 0472CCC0 -> 05309A00 raises request 0AFAEE19 and waits for state 3 before calling 0852FE10. Source: target/handoff-row-completion.md.'),
    (0x0449d8c0, 'RunRetailStartupJobA3EB99CC', '803d9168ee09',
     'Static inference from stock code. Row 252 callback tests [0E384158]; zero enqueues 0472CCC0 via 0449D8F5 -> 008DE790; AL=1 on both arms (0449D8FB/FD). The counted join has no direct readiness-byte read or placement wait. Existing name kept. Source: target/handoff-row-completion.md, target/census/pending-rows-status.md.'),
    (0x0472ccc0, 'RunRetailIndependentTransientPlacementJob', '803d9174c509',
     'Candidate role (inference). Row-252 independent job: rechecks ready, increments scope 0E3BDD70 at 0472CCDE, 05309A00 raises request 0AFAEE19 and waits for state 0AFAEDF0 == 3, 0852FE10 drains, clears request, CAS 3->0, decrements scope; true at 0472CD3D/3F. Source: target/handoff-row-completion.md, target/census/pending-rows-status.md.'),
    (0x0113c915, 'RegularFrameAdmissionCasZeroToFour', 'f00fb10dd324',
     'Static inference from stock code. Admission CAS 0->4 (ecx=4, which is why rcx=4 at every frame-input hit) before 0113C923 RunInitialFrameSetup; AL=0 from begin releases admission (4->0) at 0113D259 without a frame; AL=1 continues at 0113C930 post-admission owner and native finish 0113D221. Source: target/handoff-stall-diagnosis.md.'),
    (0x0318c870, 'RunInitialFrameSetup', '554889e54157',
     'Static inference from stock code. Called from the regular callback at 0113C923; calls SetupInitialFrameTargets at 0318C899. Source: target/handoff-stall-diagnosis.md.'),
    (0x01988680, 'SetupInitialFrameTargets', '554889e54157',
     'Static inference from stock code. Frame-begin block at 019886AF (mov rax,fs:0), BeginRendererFrameRecording 019886BF, sceKernelReadTsc 019886CB. Not a wait/spin loop and not a frame-input reader; staged PE jumps to skylinevice_begin_regular_frame (hook span 019886AF..01988713). Source: target/handoff-stall-diagnosis.md.'),
    (0x019886af, 'RegularFrameBeginHookSite', '64488b042500',
     'Survey3: 318 hits; r3b-survey4: all 35 admissions true. See handoff-stall-diagnosis.md.'),
    (0x08adc6b0, 'ResetRetailStartupSchedulerRows', '488b078b483c',
     'Static inference from stock code. Scheduler reset: 08ADC6B6 initialises remaining count S+0xB0 from row count S+0x3C; 08ADC713 sets state 2 (enabled branch), 08ADC7B0 sets state 1 on the alternate; row +0x70 gate token counter, +0xC9..CC predecessor bytes, +0xF6 bit0 edge-bearing. Source: target/handoff-blocked-jobs.md, target/census/pending-rows-status.md.'),
    (0x08abee10, 'RunRetailStartupSchedulerRowWorker', '554889e54157',
     'Static inference from stock code. Worker: publishes the TLS row (08ABEEE2), admission flags/predicate (08ABEF42), state 4 (08ABEF71), claim context (08ABEF7F), calls [row+0x50] (08ABEFBD), clears claim (08ABEFC1); true return takes 08ABEFE9 then 08ABF07C -> 00796190; false return takes 08ABF15B (not counted retirement). Source: target/census/pending-rows-status.md.'),
    (0x08abf0a2, 'DecrementRetailSchedulerRemainingCount', 'f0ff8bb00000',
     'Static inference from stock code. Atomic decrement of [S+0xB0] for non-phase-3 rows; last counted retirement 08ABF100/116 invokes the scheduler +0x50 completion virtual, 08ABF134 decrements event counters from S+0x98 (count S+0xA8), 08ABF149 -> sceKernelSetEventFlag (0x80000001 sets bit 1). Source: target/census/pending-rows-status.md.'),
    (0x00796190, 'RetireRetailStartupSchedulerRow', '554889e54157',
     'Static inference from stock code. Row retirement: writes [row+0xF0]=0 at 007961BC, queues the row (per-lane queue stride 0x210 indexed by [gate+11], push 727720(ctx,out,7,4)) and can release dependent work (00796243). Source: target/handoff-blocked-jobs.md, target/census/pending-rows-status.md.'),
    (0x007941e0, 'RetailStartupSchedulerPump', '554889e54157',
     'Candidate role (inference). Initializer/scheduler pump that can retire excluded rows (0079493D/9CF; counted decrements 007949C0/00794A52). Source: target/census/pending-rows-status.md.'),
    (0x028a8ef0, 'RetailStartupJoinCallbackPostlude', '554889e54157',
     'Candidate role (inference). Dedicated join callback postlude using the same clear (028A8FC2 -> 00796190) and decrement (028A8FE5) machinery for its own row. Source: target/census/pending-rows-status.md.'),
    (0x03796a40, 'AddRetailStartupSchedulerDependencyEdge', '554889e54157',
     "Static inference from stock code. Edge array at [[row+0x80]+0x20][row+0x88]+0xF00, list +0xF10; dependencies live in the scheduler stage tables, not in row +0x70. 115 registrars call it as 'just registered row depends on lookup(hash)'. Existing name kept. Source: target/handoff-blocked-jobs.md."),
    (0x03798070, 'LookupRetailStartupRowByHash', 'ffcf89f821d0',
     'Candidate role (inference). Open-address hash lookup used by the registrars (3797730, 3797C40, 3798350, ...). Source: target/handoff-blocked-jobs.md.'),
    (0x0283db90, 'RegisterRetailStartupRowWithCallable', '554889e54157',
     'Candidate role (inference). Row registration helper used at 04244E98 (rows d5c26ce5, 8b2d60ef, a599b5cb=109, 36cc186c=110, c03edda4=111). Source: target/handoff-blocked-jobs.md.'),
    (0x009570c0, 'DispatchRetailStartupJobThroughCallableRecord', '4889f84889f7',
     'Static inference from stock code. Forwarding thunk (mov rax,rdi; mov rdi,rsi; jmp [rax]); rows 108,109,117,118,119,124,167,174,175,176 all show callable 0x26D9580 (a *a1=*a2 copy thunk); real bodies unresolved. Existing name kept. Source: target/handoff-blocked-jobs.md.'),
    (0x0449dff0, 'RunRetailMountedStartupResourcesJob', '554889e54157',
     'Candidate role (inference). Inference: row 108 invoke target; spins usleep(1000) until byte 0DCF432D == 1, inits tables, walks 192-byte resource records of 0E7C42A0 (kinds 217/218), opens each via 01C9D9E0 and [vtbl+0x2A0], registers ids (08ADCB80), finally 06713BA0. One sceKernelAprResolveFilepathsWithPrefixToIdsAndFileSizes per path (083F9530 -> 043877D0). Source: target/handoff-blocked-jobs.md.'),
    (0x06713ba0, 'DispatchRetailMountedStartupResources', '554889e54157',
     'Candidate role (inference). Final step of the mounted startup resources job 0449DFF0. Source: target/handoff-blocked-jobs.md.'),
    (0x083f9530, 'BuildRetailFileRecordWithMtime', '554889e54156',
     'Candidate role (inference). std::filesystem stat per path; builds a 32-byte file record with mtime; caller is the generic file open 03F8FFC0 (03F901AA); leads to 043877D0 -> APR resolve. Source: target/handoff-blocked-jobs.md.'),
    (0x03f8ffc0, 'OpenRetailFileGeneric', '554889e54157',
     'Candidate role (inference). Generic file open (caller of 083F9530 at 03F901AA). Source: target/handoff-blocked-jobs.md.'),
    (0x00e8c1f0, 'RetailCountingSemaphoreWaitSlowPath', '554889e54157',
     "Static inference from stock code. Counting-semaphore slow path: fast path CAS on the 64-bit word at a1 (high dword count, low byte waiter slot), slow path parks on one of 126 pooled sceKernelCreateSema('sema',1,0,0x7FFF) handles (table 0E0EF970); 120+ callers; sceKernelWaitSema at 00E8C2F8 (return 00E8C2FD). Source: target/handoff-blocked-jobs.md."),
    (0x00e8c2f8, 'CallSceKernelWaitSemaPooledSlot', 'e8f3b20d0843',
     'Observed in boot. r3c-survey2: row 126 (tid 11c8) and two idle pool workers (tids 1320, 28e0) parked here (NID Zxa0VhQVTsk -> WaitForMultipleObjects). Producer is another engine thread or a PC sceKernelSignalSema. Source: target/handoff-blocked-jobs.md.'),
    (0x0449ded0, 'RunRetailRendererModuleInitPass2Job', '554889e5bf02',
     'Static inference from stock code. Row 126 callback (hash 4237c6ed): sub_44CAFD0(2); return 1. 44C8450, 387C740, callback 02BAE7D0 via RendererPostOwnerDispatchSource, 456FC90(2), 44CCA10(2), A01C10, 9E8F90; registered at 04253A46 in 0424FBE0 (18 rows). Source: target/handoff-blocked-jobs.md.'),
    (0x044cafd0, 'RunRetailRendererModuleInitStage', '554889e54157',
     'Candidate role (inference). Called with 2 by row 126 callback 0449DED0. Source: target/handoff-blocked-jobs.md.'),
    (0x0654d070, 'RunRetailFullEffectDatabaseStartupJob', '554889e54157',
     'Static row 92 (hash 5FDC36D5): 08547EE0 mounted FXDB, ~100 classed semantic lookups, 02525EC0 immediate-view effect and 0394F6A0 rotating constants. Observed claimed in r3c-survey2 in native parse with publication absent in that trace; exact cause unproved, matching IOCP serial 4 does not prove a race. Source: target/handoff-blocked-jobs.md, target/handoff-fxdb-race.md.'),
    (0x0449c706, 'CallCompleteCountedStartupGroupJoin', 'e8350f000048',
     'Static inference from stock code. Counted join: 0449D640 first joins the embedded record S+0x5A8 (08ADC8C5, bit 1 mode 0x21), then the separate outer word S+0x48 (0449D655) and waits on S+0x50 (0449D67D). Return to the initial thread at 0449C70B. Source: target/census/pending-rows-status.md.'),
    (0x0449d640, 'JoinCountedStartupGroupAndOuterWord', '554889e55350',
     "Static inference from stock code. Scheduler join helper; embedded callback S+0x50 at 08ADC935; cleanup/ring callbacks 0449D6FD precede the real outer return 0449C70B. CPU/kernel scheduler events, not Vulkan fence labels or the renderer's 0E3BDD70 scope count. Source: target/census/pending-rows-status.md, target/handoff-stall-diagnosis.md."),
    (0x0449c70b, 'MainThreadReturnFromCountedStartupJoin', '488b1d8ef583',
     'Witness site (static address, reach not observed). Menu milestone witness MENU_MAIN_THREAD_RETURN (post-group flag); ENGINE_STARTUP_SITE never fired in survey1, so the 253-job group had not drained. Source: target/handoff-menu-milestone.md, target/handoff-stall-diagnosis.md.'),
    (0x041e4c7f, 'MenuLifecycleStage3Publish', '66c740120300',
     'Witness site (static address, reach not observed). Menu witness site MENU_LIFECYCLE_STAGE3_PUBLISH (role from the witness table; static address, reach unobserved). Source: target/handoff-menu-milestone.md.'),
    (0x04498840, 'MenuLifecycleEnter04498840', '554889e5e817',
     'Witness site (static address, reach not observed). Menu witness site MENU_LIFECYCLE_ENTER (lifecycle entry; reach unobserved). Source: target/handoff-menu-milestone.md.'),
    (0x01848c70, 'MenuLifecycleTick01848C70', '554889e54157',
     'Witness site (static address, reach not observed). Menu witness site MENU_LIFECYCLE_TICK (normal push rbp prologue; reach unobserved). Source: target/handoff-menu-milestone.md.'),
    (0x018490b7, 'MenuLifecycleUpdateTail018490B7', '488d0542628a',
     'Witness site (static address, reach not observed). Menu witness site MENU_LIFECYCLE_UPDATE_TAIL (reach unobserved). Source: target/handoff-menu-milestone.md.'),
    (0x0184daf0, 'MenuLifecycleFrameTextures0184DAF0', '554889e54157',
     'Witness site (static address, reach not observed). Menu witness site MENU_LIFECYCLE_FRAME_TEXTURES (reach unobserved). Source: target/handoff-menu-milestone.md.'),
    (0x08d55eb0, 'MenuLifecycleInitialFrame08D55EB0', '554889e54157',
     'Witness site (static address, reach not observed). Menu witness site MENU_LIFECYCLE_INITIAL_FRAME (reach unobserved). Source: target/handoff-menu-milestone.md.'),
    (0x0449a4a3, 'MenuGameStateChangeSite', '4183fe100f87',
     'Witness site (static address, reach not observed). Menu witness site logging each change of dword 0DCEC710 (game state). Source: target/handoff-menu-milestone.md.'),
    (0x08cf3ff0, 'LoadRetailScaleformStoreMovie', '554889e54157',
     'Witness site (static address, reach not observed). Menu witness MENU_ASSET_LOAD: first local slot != 49 after the join (49 = input_icons control); dumps 0x80 bytes of the GFX (exporter name near +0x22). Source: target/handoff-menu-milestone.md.'),
    (0x051c47f0, 'RequestRetailUiMovieByKey', '554889e54157',
     'Candidate role (inference). Menu witness MENU_UI_REQUEST: return RVA and keys (inferred role). Source: target/handoff-menu-milestone.md.'),
    (0x031b6bd6, 'MenuUiSlideshowInactiveCheck', '803dfbbedd07',
     'Witness site (static address, reach not observed). Menu witness MENU_UI_SLIDESHOW_INACTIVE: byte 0AF92AD8 != 1 (reach unobserved). Source: target/handoff-menu-milestone.md.'),
    (0x018e4698, 'OrderedUiRecordRead', 'ff5130488d05',
     'Witness site (static address, reach not observed). Menu witness MENU_UI_ORDERED_RECORD: vtable, order and draw RVA (budgeted). Source: target/handoff-menu-milestone.md.'),
    (0x01a21276, 'ScaleformDrawNonemptyCountSite', 'e8b5cc66fe4d',
     'Witness site (static address, reach not observed). Menu witness MENU_UI_DRAW_NONEMPTY / MENU_UI_DRAW_AFTER_ASSET: ESI = primitive count > 0; meaning for non-ring draw paths unproven. Source: target/handoff-menu-milestone.md.'),
    (0x01a204f2, 'ScaleformTexturedPrimitiveSite', 'e82928000041',
     'Witness site (static address, reach not observed). Menu witness MENU_UI_TEXTURED_PRIMITIVE (once). Source: target/handoff-menu-milestone.md.'),
    (0x01a1e599, 'SchedulerFrameFinishCounterSite', 'e852f2ffff31',
     'Witness site (static address, reach not observed). Menu witness finish counter (counts epochs); staged bytes are the installed jmp. Source: target/handoff-menu-milestone.md.'),
    (0x083957d8, 'AudioContextCreateCallSite', '818e01c4e279',
     'Witness site (static address, reach not observed). Menu witness MENU_AUDIO_CONTEXT_CREATE (rc in EAX). Source: target/handoff-menu-milestone.md.'),
    (0x08397811, 'AudioAdvanceSite', 'b39a054c89c0',
     'Witness site (static address, reach not observed). Menu witness MENU_AUDIO_PCM_NONEMPTY: group-0 bed floats at [rbp-0x448]. Source: target/handoff-menu-milestone.md.'),
    (0x04167d92, 'AudioPushSite', 'bcfcffffffc1',
     'Witness site (static address, reach not observed). Menu witness MENU_AUDIO_PCM_SUBMIT_AFTER_NONEMPTY. Source: target/handoff-menu-milestone.md.'),
    (0x08412402, 'TitlePadReadSite', '83bbb0050000',
     'Witness site (static address, reach not observed). Menu witness MENU_PAD_READ / MENU_PAD_BUTTONS (same site as ps5-menu-pad-witness 4060). Source: target/handoff-menu-milestone.md.'),
    (0x01bc5054, 'CreateAmbientIndirectArgsRoot', 'e87708a10048',
     'Candidate role (inference). Candidate role: creates the ambient indirect-args root (D0B5518). Source: target/handoff-ambient-classify.md, tools/ida/ps5_wave2_remaining.md.'),
    (0x01bc50a5, 'CreateAmbientIndirectArgsView', 'e8968a79ff48',
     'Candidate role (inference). Candidate role: view over the ambient indirect-args root. Source: target/handoff-ambient-classify.md.'),
    (0x03c62300, 'InitAmbientMapSemantics', '554889e54156',
     'Candidate role (inference). Candidate role: ambient map semantic word init. Source: target/handoff-ambient-compute.md.'),
    (0x00137427, 'ClassifySharedCameraOriginInputs', 'c5fa6fa70004',
     'Candidate role (inference). Candidate role (ambient classify). Source: target/handoff-ambient-classify.md.'),
    (0x00137639, 'PublishCameraDerivedOriginBlock', 'c5f811ac24a0',
     'Candidate role (inference). Candidate role (ambient classify); camera origin block bound at ctx+0x5540+8*(E3D1D12>>2) read at 0013799D, size word 0x1E0 at 001379A5, words +0xC0/+0xC4. Source: target/handoff-ambient-classify.md, target/handoff-ambient-wire.md.'),
    (0x031845c3, 'WriteAmbientUniformWidth', '899dacf8ffff',
     'Candidate role (inference). Candidate role (ambient classify). Source: target/handoff-ambient-classify.md.'),
    (0x06547443, 'InternFrameBoundsSemantic', 'bfe425876e31',
     'Candidate role (inference). Candidate role (ambient classify). Source: target/handoff-ambient-classify.md.'),
    (0x0132577c, 'ConvertFrameClassifyZBounds', 'c5d22a3d74e6',
     'Candidate role (inference). Candidate role; 0132579A and 01325883/01325962 write FrameClassify Z bounds 0/1. Source: target/handoff-ambient-classify.md.'),
    (0x01325883, 'WriteFrameClassifyZBound0', 'c5fa11b8d006',
     'Candidate role (inference). Candidate role. Source: target/handoff-ambient-classify.md.'),
    (0x01325962, 'WriteFrameClassifyZBound1', 'c5fa11a0dc06',
     'Candidate role (inference). Candidate role. Source: target/handoff-ambient-classify.md.'),
    (0x02d759cc, 'ReadAmbientArgsViewAccess', '488b056dfb33',
     'Candidate role (inference). Candidate role: reader of D0B54A8 args view access (02D75A92, 03C62817, 062F0D44, 062F3EF5/3F2F/4168 also read it and are not shown covered). Source: target/handoff-ambient-classify.md, target/handoff-ambient-wire.md.'),
    (0x03184b3a, 'AmbientLiveUploadCaptureSite', '0fb7057909f3',
     'Static inference from stock code. Detour site (ambient-wire): captures the 0x120-byte payload at [rbp-0x760] that stock 03184BFE -> 0026A900 uploads into D0B54A8; sets byte [ctx+0x12124]=1 (stock dirty store at 03184B75/BBF); resumes at 03184C03 only when row189 owns D0B54A8 natively and both typed-grid pairs opted in. Opt-in OFF. Source: target/handoff-ambient-wire.md, target/integ-r4-report.md.'),
    (0x0134f963, 'WriteBillboardCountCell', '48898b982101',
     'Candidate role (inference). Writer of [ctx+0x12198] (billboard count; readers not enumerated). Source: target/handoff-billboard-readers.md.'),
    (0x0022a626, 'ClearBillboardCountCell', '48c787982101',
     'Candidate role (inference). Clear of [ctx+0x12198]. Source: target/handoff-billboard-readers.md.'),
    (0x02524170, 'WarmRetailGraphicsRecipeTechnique', '554889e54157',
     'Candidate role (inference). Candidate role; warm path skips the 25263C0 recipe tables. Source: target/handoff-billboard-readers.md.'),
    (0x02523e90, 'WarmBillboardRecipeTechniques', '554889e54157',
     'Candidate role (inference). Candidate role. Source: target/handoff-billboard-readers.md.'),
    (0x02524220, 'WarmBillboardRecipeTechniquesTail', '554889e54156',
     'Candidate role (inference). Candidate role. Source: target/handoff-billboard-readers.md.'),
    (0x063487d0, 'TranslateBillboardDrawRecord', '554889e54157',
     'Candidate role (inference). Inference of role. Source: target/handoff-billboard-readers.md.'),
    (0x0699d430, 'RetireBillboardBanksAndParamBlock', '554889e54157',
     'Candidate role (inference). Candidate role. Source: target/handoff-billboard-readers.md.'),
    (0x0135a317, 'RetailAllocatorAllocate', 'ff104885c00f',
     'Candidate role (inference). Allocator Allocate (billboard readers handoff). Source: target/handoff-billboard-readers.md.'),
    (0x0135a68e, 'RetailAllocatorOomDiagnostic', 'ff5030cd414c',
     'Candidate role (inference). Allocator OOM diagnostic. Source: target/handoff-billboard-readers.md.'),
    (0x0135a98e, 'RetailAllocatorOwns', 'ff90d0000000',
     'Candidate role (inference). Allocator Owns. Source: target/handoff-billboard-readers.md.'),
    (0x0135a9a2, 'RetailAllocatorFree', 'ff5010eb99be',
     'Candidate role (inference). Allocator Free. Source: target/handoff-billboard-readers.md.'),
    (0x0135aa4e, 'RetailAllocatorOwnsInList', 'ff90d0000000',
     'Candidate role (inference). Allocator owns-in-list. Source: target/handoff-billboard-readers.md.'),
    (0x0643ddb1, 'TerrainExternalShellPublished', '488b0d38c132',
     'Candidate role (inference). Terrain3/4 shell publish site. Source: target/handoff-row181-terrain4.md.'),
    (0x0643dcdb, 'TerrainAtlasPublishAfterBacking', '4883c420bf60',
     'Candidate role (inference). Terrain atlas publication after backing. Source: target/handoff-row181-terrain3.md.'),
    (0x0643e7a3, 'TerrainAtlasRetireBeforeDestroy', 'e8e8ff900248',
     'Candidate role (inference). Atlas retire before destroy. Source: target/handoff-row181-terrain3.md.'),
    (0x0135512e, 'RiverTileCpuUploadCopy', '488b5018488b',
     'Candidate role (inference). River tile CPU capture. Source: target/handoff-row181-river-2.md.'),
    (0x014c9d40, 'BuildHalfFloatLutBuffers', '554889e54157',
     'Candidate role (inference). River LUT buffers; shared 014C9F40 -> 014CA270 cut has one writer prim_misc. Source: target/handoff-row181-river-2.md.'),
    (0x03cf2a30, 'GetTileFootprintBytes', '8b877c030000',
     'Candidate role (inference). River tile footprint query. Source: target/handoff-row181-river-2.md.'),
    (0x03cf2a40, 'CopyTileCpuDataToGpuTiled', '554889e54157',
     'Candidate role (inference). River tiled copy. Source: target/handoff-row181-river-2.md.'),
    (0x04192787, 'PublishRiverTileNative', '488b034981c5',
     'Candidate role (inference). River handoff publish. Source: target/handoff-row181-river-2.md.'),
    (0x069a0199, 'RetireRiverTileNative', '488b9c088002',
     'Candidate role (inference). River handoff retire. Source: target/handoff-row181-river-2.md.'),
    (0x019886b8, 'FrameWorkerGuestGraphicsContext', '4c8bb8d8ffff',
     'Candidate role (inference). Reader-deferred context site. Source: target/handoff-reader-deferred-2.md.'),
    (0x01a21269, 'PreparedBatchHalGraphicsContext', '4d8bb424a09b',
     'Candidate role (inference). Reader-deferred context site. Source: target/handoff-reader-deferred-2.md.'),
    (0x0318d6af, 'InitialFrameGraphicsContextForCopy', '4c8bb1d8ffff',
     'Candidate role (inference). Reader-deferred context site. Source: target/handoff-reader-deferred-2.md.'),
    (0x0645a530, 'MirrorGraphicsClearWorkerContext', '4c8bb0d8ffff',
     'Candidate role (inference). Reader-deferred context site. Source: target/handoff-reader-deferred-2.md.'),
    (0x01a206d7, 'StageRetailScaleformClipRows2D', '488b0f488b51',
     'Candidate role (inference). SF publish staging. Source: target/handoff-sf-publish.md.'),
    (0x01a20bc4, 'StageRetailScaleformTexgenRows2D', '488b0f488b51',
     'Candidate role (inference). SF publish staging. Source: target/handoff-sf-publish.md.'),
    (0x038667d4, 'SamplerSlotNearest0', '4589aee80100',
     'Candidate role (inference). Scaleform texture manager sampler slot 0 (nearest). Source: target/handoff-sf-publish.md.'),
    (0x0386686a, 'SamplerSlotNearest1', '4589aeec0100',
     'Candidate role (inference). Sampler slot 1 (nearest). Source: target/handoff-sf-publish.md.'),
    (0x03866900, 'SamplerSlotNearest2', '4589aef00100',
     'Candidate role (inference). Sampler slot 2 (nearest). Source: target/handoff-sf-publish.md.'),
    (0x0386681f, 'SamplerSlotLinear3', '4589aef40100',
     'Candidate role (inference). Sampler slot 3 (linear). Source: target/handoff-sf-publish.md.'),
    (0x038668b5, 'SamplerSlotLinear4', '4589aef80100',
     'Candidate role (inference). Sampler slot 4 (linear). Source: target/handoff-sf-publish.md.'),
    (0x03866946, 'SamplerSlotLinear5', '4589befc0100',
     'Candidate role (inference). Sampler slot 5 (linear). Source: target/handoff-sf-publish.md.'),
    (0x0050cb8e, 'RetailRenderTargetCtxResetArm', '488bbb580200',
     'Candidate role (inference). Ctx reset arm of 0050C0F0. Source: target/handoff-ui-restore-2.md.'),
    (0x00513fc3, 'CallScaleformHalDrawPrimitive', 'e8d8bf500149',
     'Candidate role (inference). Ordinary ring HAL draw call. Source: target/handoff-sf-publish.md.'),
    (0x01a1ffa0, 'ScaleformHalDrawPrimitive', '554889e54157',
     'Candidate role (inference). HAL draw (ordinary ring); window used by sf-publish. Source: target/handoff-sf-publish.md.'),
    (0x018e5027, 'OrderedUiStopSite018E5027', 'e8f40091ff48',
     'Witness site (static address, reach not observed). Ordered-walker/fade-fallback stop (see ui-composite). Source: target/handoff-ui-composite.md.'),
    (0x018e47b4, 'OrderedUiStopSite018E47B4', '80bf2c220100',
     'Witness site (static address, reach not observed). Ordered-walker stop. Source: target/handoff-ui-composite.md.'),
    (0x018e4816, 'OrderedUiStopSite018E4816', '80b82c220100',
     'Witness site (static address, reach not observed). Ordered-walker stop. Source: target/handoff-ui-composite.md.'),
    (0x018e47ed, 'OrderedUiStopSite018E47ED', 'e8ce618fffe9',
     'Witness site (static address, reach not observed). Ordered-walker stop. Source: target/handoff-ui-composite.md.'),
    (0x018e488a, 'OrderedUiStopSite018E488A', 'e931618fff80',
     'Witness site (static address, reach not observed). Ordered-walker stop. Source: target/handoff-ui-composite.md.'),
    (0x018e44df, 'OrderedUiStopSite018E44DF', '80bf2c220100',
     'Witness site (static address, reach not observed). Ordered-walker stop. Source: target/handoff-ui-composite.md.'),
    (0x018e45cc, 'OrderedUiStopSite018E45CC', 'e80f3fa203e9',
     'Witness site (static address, reach not observed). Ordered-walker stop. Source: target/handoff-ui-composite.md.'),
    (0x052520a1, 'FadeFallbackStopSite052520A1', '8a832c220100',
     'Witness site (static address, reach not observed). Fade-fallback stop. Source: target/handoff-ui-composite.md.'),
    (0x05252171, 'FadeFallbackStopSite05252171', 'e8ca9bf9fb48',
     'Witness site (static address, reach not observed). Fade-fallback stop. Source: target/handoff-ui-composite.md.'),
    (0x0525227d, 'FadeFallbackStopSite0525227D', 'e8be9af9fb48',
     'Witness site (static address, reach not observed). Fade-fallback stop. Source: target/handoff-ui-composite.md.'),
    (0x052521d5, 'FadeFallbackStopSite052521D5', 'e8e687f8fbe9',
     'Witness site (static address, reach not observed). Fade-fallback stop. Source: target/handoff-ui-composite.md.'),
    (0x042385ff, 'CreateReconstructionDepthPrimary', 'e80cf898fd48',
     'Static inference from stock code. Producer of primary 0BF1A428 (depth format 14, usage 148). Source: target/handoff-survey-stops3-7.md.'),
    (0x04237433, 'CreateFirstHalfSizeSceneTarget', 'e808f198fd48',
     'Static inference from stock code. Producer of 0BF1A3B0 (format 2A). Source: target/handoff-survey-stops3-7.md.'),
    (0x04238767, 'CreateWritableSceneMipChain', 'e8d4dd98fd48',
     'Static inference from stock code. Producer of 0BF1A440/448/438 (format 29, two mips). Source: target/handoff-survey-stops3-7.md.'),
    (0x040a789d, 'SetupB2B5FixedHashParams', 'bab200b300be',
     'Static inference from stock code. B2-B5 fixed-hash setup (040A789D..040A78B8, hash 625DE99A). Source: target/handoff-refusals-r3.md.'),
    (0x08530c20, 'PlannerDescriptorRebindOriginal', '554889e54157',
     'Static inference from stock code. Original planner; inline UD2 guard in the PE. Source: target/handoff-survey-stop1.md.'),
    (0x0852ff57, 'LegacyDescriptorIdRepublish', '0fb77612488b',
     'Static inference from stock code. Legacy descriptor-ID republish bypassed by native placement. Source: target/handoff-prim-viewlists.md.'),
    (0x01a1e5e0, 'RunSchedulerFrameCleanupTarget', '8b475cf7d0a8',
     'Static inference from stock code. Frame cleanup target; vtables A3E60E0 / A3E64A0 slots +0x118 -> 01A1E6E0 / 08EE8340 and +0xD0 -> 01A1E6F0 / 00011550. Source: target/handoff-frame-cleanup.md.'),
    (0x00000070, 'IsRendererStampComplete', '554889e54157',
     'Static: query separates physical labels from logical ticket mappings; pending FF sentinel is not completion. Source: target/handoff-lane-tickets.md.'),
    (0x00001340, 'InitAgcToolkitProgramBank', '554889e54157',
     'Static: preserve original cold bank; the optional registration group can be skipped via its actual return gate. Source: target/handoff-row180-drain.md.'),
    (0x00001f7d, 'SkipToolkitRegistrationsWhenUnavailable', '0f85e1f3ffff',
     'Static: nonzero registration status skips the optional 62 resource registrations; original cold bank can continue. Source: target/handoff-row180-drain.md.'),
    (0x000a5c75, 'InlineAggregateAcbTicketCounterAdvance', '49897e384989',
     'Static: independent inline writer, not covered by the 0158DA20 entry. Source: target/handoff-lane-tickets.md.'),
    (0x000a8924, 'InlineAggregateAcbPhysicalMapping', '4c872848b8ff',
     'Static: independent inline writer publishes mapping, not covered by 0158DA20. Source: target/handoff-lane-tickets.md.'),
    (0x000b491a, 'PublishPhysicalDcbLaneZeroIssuedStamp', '4c892ddfa330',
     'Static: publish actual physical lane-0 stamp after submit, not an aggregate ticket. Source: target/handoff-lane-tickets.md.'),
    (0x00255cc0, 'WaitForRendererStamp', '554889e54157',
     'Static: waits on physical mapping for logical ticket, returns untagged retired logical cursor; stock physical bit-55 delta. Source: target/handoff-lane-tickets.md.'),
    (0x00255d18, 'CompareLogicalWaitCursor', '4c85e90f8499',
     'Static: modular bit-55 compare, not physical-label delta. Source: target/handoff-lane-tickets.md.'),
    (0x00255dcc, 'RecursivelyWaitMappedPhysicalStamp', 'e8effeffff48',
     'Static: consumes physical mapping after pending-waiter branch. Source: target/handoff-lane-tickets.md.'),
    (0x00255df3, 'CompareLogicalRetiredCursorAfterWait', '4885ca0f853d',
     'Static: rechecks logical retired cursor in blocking wait. Source: target/handoff-lane-tickets.md.'),
    (0x00727720, 'EnqueueRetailSchedulerLaneEntry', '554889e54157',
     'Static per-lane queue push from 00796190 (lane stride 0x210). Source: target/handoff-blocked-jobs.md.'),
    (0x007961bc, 'ClearRetailStartupRowStateAtRetirement', 'c787f0000000',
     'Static: row+0xF0 to zero before release/decrement. Source: target/census/pending-rows-status.md.'),
    (0x0113c928, 'SelectRegularFrameBeginRetryOrContinue', '84c00f842909',
     'Static: AL=0 follows admission release then a fresh tick; r4-survey2 all 74 declined epochs later admitted. AL=1 takes post-admission continuation. Source: target/handoff-frame-declines.md.'),
    (0x0113d259, 'ReleaseRegularFrameAdmissionAfterDecline', '31dbb8040000',
     'Static: stock 4-to-0 CAS; no frame finish or flip on this branch. Source: target/handoff-frame-declines.md.'),
    (0x011de090, 'SelectRetailLinkedPassVariation', '4c8b87680c00',
     'Static: reference for retained effect identity lookup by bound pass ctx+121D8; fixture-only lowerings do not imply retail draw coverage. Source: target/handoff-reader-pipelines.md.'),
    (0x0158da20, 'ReserveAndPublishAggregateAcbTicket', '554889e54157',
     'Static: preincrement low-56 logical ticket, lanes 8-12; publishes record+38/+40 and +48 map slot. No retail producer enrolled. Source: target/handoff-lane-tickets.md.'),
    (0x0158dd67, 'PublishLogicalAcbReceipt', '4c8939498745',
     'Static: stores tagged logical receipt through record+40 after physical issue. Source: target/handoff-lane-tickets.md.'),
    (0x0158dd6a, 'PublishPhysicalStampIntoLogicalAcbSlot', '498745004c8b',
     'Static: exchange physical mapping through record+48 after submit. Source: target/handoff-lane-tickets.md.'),
    (0x01911471, 'MaterializeC26EnvironmentPassCallback', '4c8d05382b46',
     'Static: materializes 02D73FB0, tail to 02D73FC0; seven-digit shorthand in the handoff is missing the repeated 1 (same 019113C0 function). Source: target/handoff-row180-c26-readers3.md.'),
    (0x0191147b, 'PublishC26EnvironmentPassCallback', '4c8942084889',
     'Static: queue work-item +8 callback; not a direct slot-14 call to the pass. Source: target/handoff-row180-c26-readers3.md.'),
    (0x019114c8, 'EnqueueC26EnvironmentPassCallback', '488954f15089',
     'Static: bounded producer enqueue; no proof of consumer execution. Source: target/handoff-row180-c26-readers3.md.'),
    (0x01914620, 'CompleteRetailMetadataStoreStreamingRecord', 'b001c3cccccc',
     'Row 184 / EB5543D3 shares this true-return stub with other rows; preserve dependency on 183. No row-local publisher. Source: target/census/pending-rows-status.md.'),
    (0x01963f7b, 'TestCameraUpdateActiveGate', '80bf14070000',
     'Static: CPU gate in camera update; no dynamic recorder reach proved by the drain walk. Source: target/handoff-row180-drain.md.'),
    (0x02525ec0, 'ResolveRetailFullReadyImmediateViewEffect', '554889e5488d',
     'Static row 92 child after mounted catalog load. Source: target/handoff-blocked-jobs.md.'),
    (0x0252f350, 'BuildRetailPostDrainWeatheringRecipe', '554889e54157',
     'Static: distinct from 064D2B11; four selector bytes plus 42 classed ids, with interleaved allocations and full pass records. Source: target/handoff-row180-weathering.md.'),
    (0x0252f803, 'CreateWeatheringSeededBuffer', 'e868fb6e0048',
     'Static/fixture only: unsupported on detached weathering path, original stock call otherwise. Source: target/handoff-row180-weathering.md.'),
    (0x0252f83c, 'PublishWeatheringSecondSelectorPair', '488b0d7556ec',
     'Static/fixture only: detached splice publishes selectors 2/3 and preserves stock 0B3F55DC store. Source: target/handoff-row180-weathering.md.'),
    (0x0252f993, 'ReadWeatheringPassRecipeTables', '488b051e55ec',
     'Static/fixture only: +C68/+C78 pass tables, not covered by the narrow +C80/+CF8 header. Source: target/handoff-row180-weathering.md.'),
    (0x026d9580, 'CopyRetailStartupCallablePointer', '488b06488907',
     "Copies *a2 to *a1; does not identify the real rows' invoke bodies. The pending-row table lists shared forwarding callback ELF 009570C0. Source: target/handoff-blocked-jobs.md."),
    (0x02996468, 'DeclareRow180Effect_02996468', 'e8532bfb0048',
     'Static ledger, stock/replay: cascadeshadows_classify. Local field reads only +C80/+CF8; 0299646D stores object into [rbx], 02996470 also spills it. Original owner record is passed back to the cascade initializer; no proof for subsequent owner consumers. At 029968E0 RSI is 3, not the effect pointer (the prior linear walk was misleading). Next: Cascaded-shadow classifier recipe/owner at 02996430: cover the owner record and both processing and rendering sides. Source: target/handoff-row180-effects2.md.'),
    (0x0299de94, 'DeclareRow180Effect_0299DE94', 'e827b1fa0048',
     'Static ledger, stock/replay: rtdirectionalshadows / _bvh8. Local +C80/+CF8 only; 0299DE99 publishes [rbx+240], dynamically selected RDI name at 0299DE8E. The containing object (not the raw effect pointer) leaves by tail 0299E1DD -> 038DB7C0; that helper itself touches only its +0/+4/+8 vector header, not +240. Other enclosing-owner reads unresolved. Next: Directional-shadow owner 0299DE70 under 02F2F9A0; preserve the BVH8 gate and resolve readers of the owner slot before admission. Source: target/handoff-row180-effects2.md.'),
    (0x029a0ff1, 'DeclareRow180Effect_029A0FF1', 'e8ca7ffa0048',
     'Static ledger, stock/replay: EntityMask. Local +C80/+CF8; RCX still live at 029A11F2 -> 0299ADE0. Definitive: cell 0BED1ED8 reload at 02527001, +C68/+C78 at 02527073/7A. Next: Entity-mask binding producer 02526C00 with its deferred/named-scope recipe. Source: target/handoff-row180-effects2.md.'),
    (0x029a1372, 'DeclareRow180Effect_029A1372', 'e8497cfa0048',
     'Static ledger, stock/replay: im. Local +C80/+CF8; RDX still live at 029A13C9 -> 0299ADE0. Definitive: cell 0BED1F58 reload 025275C3, +C68/+C78 at 025275EB/F2. Next: Same entity-mask binding owner 02526C00, distinct im lane (not the admitted im return). Source: target/handoff-row180-effects2.md.'),
    (0x02d74551, 'C26LutLegacyAccessRecord', '488b15a0ae98',
     'Static/fixture only: native owned path to original untracked arm 02D745C4; not a GPU barrier. Owner remains off. Source: target/handoff-row180-c26-readers3.md.'),
    (0x02d75983, 'AmbientListAccess', '488b05aefb33',
     'Static/fixture only: D0B5605 gates list read (D0B5538). Detached native cut retains dirty byte and rejoins 02D759CC; not an empty-work gate. Source: target/handoff-ambient-readers.md.'),
    (0x02d75aa4, 'AmbientA8Access', 'ff9088010000',
     'Static/fixture only: A8 access +188 (mode 7) before the classify gate, guarded upstream in r4. Source: target/handoff-ambient-readers.md.'),
    (0x02d75b0e, 'AmbientSkyUavAccess', 'ff90b8020000',
     'Static/fixture only: pre-arm CA UAV access (+2B8) into D0B5520; enabling arm alone is insufficient. Source: target/handoff-ambient-readers.md.'),
    (0x02d76098, 'AmbientPingPongUavBindA', 'ff9098000000',
     'Static/fixture only: first +98 bind picks CA when D0B5604 != 0; sampled source is complementary. Source: target/handoff-ambient-readers.md.'),
    (0x02d76156, 'AmbientPingPongUavBindB', 'ff9098000000',
     'Static/fixture only: second +98 bind picks CA when D0B5604 == 0; sampled source is complementary. Source: target/handoff-ambient-readers.md.'),
    (0x02d770e9, 'GateC26ProbeCubeSubtree', '803dfce51509',
     'Static: 0BED56EC nonzero skips cube subtree, not earlier LUT use at 02D7419D. Source: target/handoff-row180-c26-readers3.md.'),
    (0x02f2fbee, 'DeclareRow180Effect_02F2FBEE', 'e8cd93a10048',
     'Static ledger, stock/replay: cascadeshadows_processing. Local scan passes; frame readers of 0BE85B78: +C68/+C70/+C60 at 0644BA0E, 0644BA15, 0644BA31; 0644C22E, 0644C235, 0644C290; 0644C7D7, 0644C7E3, 0644C805. Next: Cascaded-shadow processing owner/recorder 0644AFF0, 0644C660; lower pass and stage binding before publication. Source: target/handoff-row180-effects2.md.'),
    (0x02f2fe64, 'DeclareRow180Effect_02F2FE64', 'e85791a10048',
     'Static ledger, stock/replay: cascadeshadows_rendering. Local +C80/+CF8; real RSI forwarding to classifier 02F3033C -> 02996430. Same cell 0BE85DB0 is reloaded at 02F314C8 etc. Next: Cascaded-shadow init 02F2F9A0 + classifier 02996430 + rendering recipes 02F31430; keep field/parameter dispatch native. Source: target/handoff-row180-effects2.md.'),
    (0x02f319f3, 'DeclareRow180Effect_02F319F3', 'e8c875a1000f',
     'Static ledger, stock/replay: im. +C68/+C78 at 02F31A4C/53. Next: Cascade render recipe at 02F31430, not generic im. Source: target/handoff-row180-effects2.md.'),
    (0x02f31f8f, 'DeclareRow180Effect_02F31F8F', 'e82c70a10048',
     'Static ledger, stock/replay: ColorPicker. +C70/+C60/+C68 at 02F31FDF/E6/ED, after the selector match. Next: Color-picker pass/stage resolver 02F31F10. Source: target/handoff-row180-effects2.md.'),
    (0x02f36799, 'DeclareRow180Effect_02F36799', 'e82228a100bf',
     'Static ledger, stock/replay: prefilter_env_map. Local scan passes; cell 0BEFBCD0 reload 06476B75, +C68/+C70/+C60 at 06476B94/9F/BD. Local tail 02F3695B -> 02F38DC0 is not a raw effect argument. Next: Environment prefilter pass owner 06476730; the existing row180_named_scopes hook owns adjacent scope tokens, not this pass mapping. Source: target/handoff-row180-effects2.md.'),
    (0x033685e0, 'PropagateStreamingCompletionCategoryToDependencies', '554889e54157',
     'Static: filtered completion drain dependency propagation, not a GPU-completion substitution. Source: target/handoff-row180-drain.md.'),
    (0x0394797d, 'DeclareRow180Effect_0394797D', 'e83e16000048',
     'Static ledger, stock/replay: smh_modify. Local scan; empty path can leave RAX at 03947A35. Definitive 0E6766C8 reader 00123894 → +C68/+C70/+C60 at 001238A7/AE/CA; additional 030F2970 readers. Next: SMH registry owner (startup_row180_smh) and 030F2970 render binding. Source: target/handoff-row180-effects2.md.'),
    (0x03947b09, 'DeclareRow180Effect_03947B09', 'e8b214000048',
     'Static ledger, stock/replay: smh_pose_%d. +C80/+CF8 only locally; store [rbx] at 03947B0E. Caller 039482E1 builds the record at [rsp+168], then copies it into registry at 0394832B/34 (also 03948347 and 039483AD variants). Next: SMH registry owner; native pose records must own the formatted-name family and their render readers. Source: target/handoff-row180-effects2.md.'),
    (0x03948597, 'DeclareRow180Effect_03948597', 'e8240a00000f',
     "Static ledger, stock/replay: dynamic SMH name. Local +CF8/+C80 at 0394859C/AB; pointer escapes into [rdx+rcx*8+18] at 039486D5; stack ownership isn't isolated. Next: SMH registry owner 03947E20, not generic fixed-name bridge. Source: target/handoff-row180-effects2.md."),
    (0x039489d2, 'DeclareRow180Effect_039489D2', 'e8e90500000f',
     'Static ledger, stock/replay: dynamic SMH name. Local +CF8/+C80 at 039489D7/EA; pointer escapes into [rdx+rcx*8+18] at 03948B32. Next: Same SMH registry owner, separate generated variant/record. Source: target/handoff-row180-effects2.md.'),
    (0x03948e3f, 'DeclareRow180Effect_03948E3F', 'e87c01000048',
     'Static ledger, stock/replay: formatted/caller-provided name. No local field read; RSI passed at 03948ED5 -> 03949320, which stores effect at 03949331 and reads +0 at 03949343. Next: Engine 0x40 parameter-block/wrapper construction at 03948E30 / 03949320; reuse the parameter-recipe pattern, not the naked declaration bridge. Source: target/handoff-row180-effects2.md.'),
    (0x0394982a, 'DeclareRow180Effect_0394982A', 'e891f7ffff48',
     'Static ledger, stock/replay: smh_sim_%d. Store [rbx] at 0394982F; +C68/+C70/+C60 at 0394997E/8E/95. Next: SMH registry owner, simulation parameter and pass selection. Source: target/handoff-row180-effects2.md.'),
    (0x03949b23, 'DeclareRow180Effect_03949B23', 'e898f4ffff48',
     'Static ledger, stock/replay: tiled_lighting. Local publication only; 0B3EF9E0 → 0252BD49/73 → 0B9AAA10; downstream +C68/+C70/+C60 at 0091C99E/A5/C5. Next: startup_deferred_declarations (existing group precedence) + tiled-lighting frame recipe/binder; do not inject on stock fallback. Source: target/handoff-row180-effects2.md.'),
    (0x03949b38, 'DeclareRow180Effect_03949B38', 'e883f4ffff48',
     'Static ledger, stock/replay: tiled_lighting_standard. 0B3EF9E8 → 0252BD50/7A → 0B9AAA18; +C68/+C78 at 0252C553/564, 0252C58F/5A0, forwarded to 0252DC90. Next: Deferred declaration group + pass-spec recipe at 0252BD20. Source: target/handoff-row180-effects2.md.'),
    (0x03949b4d, 'DeclareRow180Effect_03949B4D', 'e86ef4ffff48',
     'Static ledger, stock/replay: tiled_lighting_wetness. 0B3EF9F0 → 0252BD57/81 → 0B9AAA20; +C68/+C78 at 0252C5CE/5DF, 0252C60D/61E; RSI at 0252C5EF -> 0252DC90. Next: Same deferred recipe owner, wetness lane. Source: target/handoff-row180-effects2.md.'),
    (0x03949b62, 'DeclareRow180Effect_03949B62', 'e859f4ffff48',
     'Static ledger, stock/replay: tiled_lighting_underwater. 0B3EF9F8 → 0252BD5E/88 → 0B9AAA28; +C68/+C78 at 0252C64C/65D, 0252C68B/69C; RSI at 0252C66D -> 0252DC90. Next: Same deferred recipe owner, underwater lane. Source: target/handoff-row180-effects2.md.'),
    (0x03949b77, 'DeclareRow180Effect_03949B77', 'e844f4ffff80',
     'Static ledger, stock/replay: tiled_lighting_global_glints. 0B3EFA00 → 0252BD65/8F → 0B9AAA30; +C68/+C78 at 0252C6CA/6DB, 0252C709/71A; RSI at 0252C6EB -> 0252DC90. Next: Same deferred recipe owner, glints lane. Source: target/handoff-row180-effects2.md.'),
    (0x03949b9e, 'DeclareRow180Effect_03949B9E', 'e81df4ffff48',
     'Static ledger, stock/replay: shadowmask / _bvh8. 0B3EFA08 → 0252BD6C/96 → 0B9AAA38; downstream +C68/+C70/+C60 at 0091C109/110/130. The stock capability selects the alternate name at 03949B98. Next: Existing deferred group + shadowmask pass owner; retain capability/unsupported-BVH8 behavior. Source: target/handoff-row180-effects2.md.'),
    (0x03949bb3, 'CallDeclareHeightBufferOffsetRow180', 'e808f4ffff48',
     'Static publication-only extension: writes 0B3EFA10 at 03949BB8; existing group splice has precedence. Source: target/handoff-row180-effects2.md.'),
    (0x03949d52, 'DeclareRow180Effect_03949D52', 'e869f2ffff0f',
     'Static ledger, stock/replay: im. +C68/+C78 at 03949D9A/DA1. Next: Engine 03949D20 effect→pass recipe (its caller is cascade child 02F341D0). Source: target/handoff-row180-effects2.md.'),
    (0x0394f6a0, 'PrepareRetailFullReadyRotatingConstantBuffer', '554889e54157',
     'Static row 92 child after mounted catalog load. Source: target/handoff-blocked-jobs.md.'),
    (0x04244e98, 'RegisterMountedStartupResourcesJobRow108', 'beef602d8b66',
     'Static registration of row 108, hash 8B2D60EF; callable record targets 0449DFF0 by inference, not the snapshot copy thunk. Source: target/handoff-blocked-jobs.md.'),
    (0x04253a46, 'RegisterRendererModuleInitPass2JobRow126', 'edc637424889',
     'Static registration of row 126, hash 4237C6ED. Source: target/handoff-blocked-jobs.md.'),
    (0x043877d0, 'ResolveRetailMountedPathToAprIdAndSize', '4885ff0f94c0',
     'Static path from 083F9530 to the single-path APR provider call. Source: target/handoff-blocked-jobs.md.'),
    (0x0449d655, 'ReadOuterStartupJoinWord', '8b434885c074',
     'Static: S+0x48 after embedded join; S+0x50 event wait at 0449D67D. Source: target/census/pending-rows-status.md.'),
    (0x05ea1c00, 'RunRetailStartupJob096EAB44', '554889e5488b',
     'Row 186 / 096EAB44; clears already-owned CPU storage, no null check. Source: target/census/pending-rows-status.md.'),
    (0x062f4110, 'AmbientPass12SharedBinder', '554889e54157',
     'Static/fixture only: picks pass variant using r8b; callers before and after the arm, so this is not an empty-work proof. Source: target/handoff-ambient-readers.md.'),
    (0x062f417a, 'AmbientPass12A8Access', 'ff9088010000',
     'Static/fixture only: +188 counterpart to 02D75AA4, behind incumbent guard. Source: target/handoff-ambient-readers.md.'),
    (0x06325562, 'DeclareRow180Effect_06325562', 'e8593a62fd48',
     'Static ledger, stock/replay: sr_denoising. This is **ELF VA**; PE RVA is 06335562. +C68/+C78 at 06325B47/4E, 06325B7F/86, 06325BB8/BF, 06325BF1/F8, 06325C2A/31, 06325C63/6A, 06325C9C/A3, 06325CD5/DC. RSI handed to 0252DC90 at 06325B62/B9B/BD4/C0D/C46/C7F/CB8/CF1. Next: startup_indirect_lighting / C08 indirect-lighting pass owner, beginning with the eight pass/parameter preparations at 06325AF8 onward and render readers of 0B3F4650. The existing selector hook at 0632554D skips both declarations on native success (063255E2), but not on stock fallback. Source: target/handoff-row180-effects2.md.'),
    (0x064768ed, 'C26CubeLegacyAccessRecord', '488b157c53a8',
     'Static/fixture only: native owned path to original untracked arm 0647695C; not a scalar. Owner remains off. Source: target/handoff-row180-c26-readers3.md.'),
    (0x06491fac, 'SelectC26LutSampledOperand', '488b0545d426',
     'Static/fixture only: use exact LUT owner token and shared pending binder 00929C60. Owner remains off. Source: target/handoff-row180-c26-readers3.md.'),
    (0x064b3f00, 'RunRetailStartupJob038ACC24', '554889e55350',
     'Observed claimed (state 4) in r4-survey2, not started (state 2) in r3c-survey2. Row 179 / hash 038ACC24. Sampled through spline LUT arena entry into Vulkan driver; nearest-export labels do not establish the deeper owner. Parsed pending predecessors 169 and 176 (partial graph); predecessor of rows 180 and 188. Exact body role not established. Source: target/handoff-blocked-jobs.md, target/ps5-stall-r4-survey2.txt.'),
    (0x064d3006, 'DeclareRow180Effect_064D3006', 'e8b55f47fd48',
     'Static ledger, stock/replay: smh_accessory. Local scan passes; 0E676360 reload at 030F5AAE, +C68/+C60/+C70 at 030F5AC1/CF/DD and 030F5B94/9B/A2. Next: SMH accessory pass/selector owner (startup_row180_smh + frame binder 030F2970). Source: target/handoff-row180-effects2.md.'),
    (0x069a1160, 'RunRetailDeferredMirrorStartupWorker', '554889e5e837',
     'Row 181 / 2F4335A5; body 0699BEA0, true only after selected callees return. No claim in r4-survey2 snapshot. Source: target/census/pending-rows-status.md.'),
    (0x07d99180, 'RunRetailStartupJobADCFCF9E', '554889e5bf30',
     'Row 182 / ADCFCF9E; clears CPU storage and allocates its CPU pool before returning true. Source: target/census/pending-rows-status.md.'),
    (0x081e76d0, 'RunRetailVfxProjectedDecalStartupWorker', '554889e55350',
     'Row 188 / 64F9373C calls 03949BF0 then decrements renderer scope; no draw success implied. Source: target/census/pending-rows-status.md.'),
    (0x081e7720, 'RunRetailStartupJob35EAEE1E', '554889e55350',
     'Row 189 / 35EAEE1E calls 03C5E790(2) then decrements renderer scope; separate from first GPU use. Source: target/census/pending-rows-status.md.'),
    (0x08524b60, 'DrainAggregateAcbRequest', '554889e54157',
     'Static: queued issue and receipt/mapping publication or separate CPU-only retirement arm. Source: target/handoff-lane-tickets.md.'),
    (0x08524b90, 'PublishQueuedLogicalAcbReceipt', '4d893c2448bb',
     'Static: queued issue counterpart to 0158DD67. Source: target/handoff-lane-tickets.md.'),
    (0x08524b9e, 'PublishQueuedPhysicalAcbMapping', '498745004821',
     'Static: queued issue counterpart to 0158DD6A. Source: target/handoff-lane-tickets.md.'),
    (0x08547ee0, 'LoadMountedEffectDatabase', '554889e54157',
     'Row 92 stock call target; r3c-survey2 sampled native parsing, not an observed return. Source: target/handoff-blocked-jobs.md.'),
    (0x08abefbd, 'InvokeRetailStartupRowCallback', '41ff555049c7',
     'Static: indirect invocation through row+0x50, with live claim at +0xD0. Source: target/census/pending-rows-status.md.'),
    (0x08adc6b6, 'PublishSchedulerCountedRemainingFromRowCount', '8988b0000000',
     'Static: copies S+0x3C into S+0xB0; not a GPU fence. Source: target/census/pending-rows-status.md.'),
    (0x08adc8c5, 'WaitEmbeddedStartupJoinEvent', 'e8e6ae480041',
     'Static: bit 1, mode 0x21, embedded record S+0x5A8; not the subsequent outer word. Source: target/census/pending-rows-status.md.'),
    (0x08adcb80, 'RegisterMountedStartupResourceId', '554889e54157',
     'Static inference from row 108 resource walk after path resolution. Source: target/handoff-blocked-jobs.md.'),
    (0x02f359c7, 'StoreRetailRasterStateInternerKey', 'c4a178118410',
     'Static: 16-byte store to 0E384990 + 0x36C + id*0x10, giving the inferred raster-key table at 0E384CFC (no direct RIP reference to the table base). Source: target/handoff-menu-providers.md.'),
    (0x0012a7e8, 'ConsumeRetailPendingDrawViewport', 'c4c17b1081e8',
     'Static: dirty bit 27; ctx+121E8/EC x/y, +121F0/F4 w/h, +121F8/FC min/max z; rounds viewport coordinates by trunc(v+0.5). Source: target/handoff-menu-providers.md.'),
    (0x0012a3f1, 'ConsumeRetailPendingDrawScissor', '418b810c2201',
     'Static: dirty bit 28; ctx+12200/+12204/+12208/+1220C x, y, w, h. Source: target/handoff-menu-providers.md.'),
    (0x01a239e2, 'ReadRetailHalEffectCacheRow', '498b87301200',
     'Static field note: HAL effect cache [HAL+0x1230][row]. Source: target/handoff-menu-providers.md.'),
    (0x0132579a, 'ConvertFrameClassifySecondZBound', 'c5d22a2562e6',
     'Static: second constituent of the frame-classify Z bounds calculation. Source: target/handoff-ambient-classify.md.'),
    (0x0354cb3b, 'RecordTerrainBcPageAccessA', 'e8502dcffce8',
     'Static: accesses BC backing in RDX, console mode 0x99/0x98; access bookkeeping is not a proven writer. Source: target/handoff-row181-terrain4.md.'),
    (0x0354cd21, 'RecordTerrainBcPageAccessB', 'e86a2bcffc64',
     'Static: counterpart BC backing bookkeeping on alternate path; does not write pixels. Source: target/handoff-row181-terrain4.md.'),
    (0x037455e8, 'RecordTerrainBcPageWarmupAccess', 'e8a3a2affc48',
     'Static: warmup access bookkeeping, separate from 03745721 atlas-to-BC copy. Source: target/handoff-row181-terrain4.md.'),
    (0x04238217, 'BuildSecondFullSizeSceneR8Target', 'e8742463ff48',
     'Static: producer of second full-size R8 group, engine format 0x3D / use 0xA8 maps to native R8_UNORM, not the existing R8Uint alias text. Source: target/handoff-survey-stops3-7.md.'),
    (0x04238280, 'PublishSecondFullSizeSceneR8WritableAlias', '4889058921ce',
     'Static: publishes writable alias to 0BF1A410; cleanup reads it at 064E6DC5. Source: target/handoff-survey-stops3-7.md.'),
    (0x04238a8a, 'CreateSceneWholeRangeBitfieldBacking', 'e841ce39fe48',
     'Static: retains CPU word count / stride 4 / kind 1 / usage 0x88 before descriptor encoding; cleanup at 064E7485. Source: target/handoff-survey-stops3-7.md.'),
    (0x01a1e6e0, 'FrameCleanupVtableA_Slot118', '488d87889e00',
     'Static target of A3E60E0 slot +0x118, not a dynamic-call witness. Source: target/handoff-frame-cleanup.md.'),
    (0x08ee8340, 'FrameCleanupVtableB_Slot118', '8a05ca978d05',
     'Static target of A3E64A0 slot +0x118, not a dynamic-call witness. Source: target/handoff-frame-cleanup.md.'),
    (0x01a1e6f0, 'FrameCleanupVtableA_SlotD0', '488d87d09d00',
     'Static target of A3E60E0 slot +0xD0, not a dynamic-call witness. Source: target/handoff-frame-cleanup.md.'),
    (0x00011550, 'FrameCleanupVtableB_SlotD0', '31c0c3cccccc',
     'Static target of A3E64A0 slot +0xD0, not a dynamic-call witness. Source: target/handoff-frame-cleanup.md.'),
)

WAVE3_DATA = (
    (0x0d0b5538, 0x01bc508a, '488905a7044f0b', 3,
     'g_ambientTypedGridListView', 'Static: CPU view root for classified list read 02D75983; typed-grid opt-in off. Source: target/handoff-ambient-readers.md.'),
    (0x0d0b5540, 0x01bc50aa, '4889058f044f0b', 3,
     'g_ambientTypedGridArgsView', 'Static: CPU view root for indirect-args grid; typed-grid opt-in off. Source: target/handoff-ambient-readers.md.'),
    (0x0b3edc90, 0x01bc4eda, '488d05af8d8209', 3,
     'g_ambientClassifierTable', 'Candidate static role: classifier table distinct from the descriptor pairs. Source: target/handoff-ambient-compute.md.'),
    (0x0d0b55d6, 0x02d75b5e, '0fb73571fa330a', 3,
     'g_ambientMapSemanticD6', 'Static semantic word used by ambient-map stock state. Source: target/handoff-ambient-compute.md.'),
    (0x0d0b55d4, 0x02d75b78, '0fb73555fa330a', 3,
     'g_ambientMapSemanticD4', 'Static semantic word used by ambient-map stock state. Source: target/handoff-ambient-compute.md.'),
    (0x0d0b55b2, 0x02d75d79, '0fb73532f8330a', 3,
     'g_ambientMapSemanticB2', 'Static semantic word used by ambient-map stock state. Source: target/handoff-ambient-compute.md.'),
    (0x0c036a94, 0x012083c1, '0fb705cce6e20a', 3,
     'g_frameBoundsSemantic', 'Static frame-bounds semantic near 06547443 classed lookup. Source: target/handoff-ambient-classify.md.'),
    (0x0c036980, 0x002076d8, '4c8b35a1f2e20b', 3,
     'g_frameClassifyState980', 'Static frame-classify state; exact ownership not inferred from its address. Source: target/handoff-ambient-classify.md.'),
    (0x0c036978, 0x0131c325, '48833d4ba6d10a00', 3,
     'g_frameClassifyState978', 'Static frame-classify state; exact ownership not inferred from its address. Source: target/handoff-ambient-classify.md.'),
    (0x0e773df8, 0x0011d25e, 'c5f22a05926b650e', 4,
     'g_frameClassifyZBound0', 'Static frame-classify bounds publication. Source: target/handoff-ambient-classify.md.'),
    (0x0e773e04, 0x0011d24d, 'c5fa2a05af6b650e', 4,
     'g_frameClassifyZBound1', 'Static frame-classify bounds publication. Source: target/handoff-ambient-classify.md.'),
    (0x0e7bbbb3, 0x0113c941, '803d6bf2670d01', 2,
     'g_orderedUiOutputPolicyB3', 'Static ordered-UI policy cell adjacent to HDR byte. Source: target/handoff-ui-hdr.md.'),
    (0x0e384158, 0x0113c94a, '803d0778240d01', 2,
     'g_transientPlacementReady', 'Static separate transient placement-ready state; row 252 can retire before the asynchronous placer sets it. Source: target/handoff-row-completion.md.'),
    (0x0bf1a5b8, 0x0113cab2, '803dffdadd0a01', 2,
     'g_orderedUiSourceCell5B8', 'Static source choice for ordered UI composition. Source: target/handoff-ui-composite.md.'),
    (0x0bf1a5c0, 0x0113caf2, '488b0dc7dadd0a', 3,
     'g_orderedUiSourceCell5C0', 'Static adjacent source choice for ordered UI composition. Source: target/handoff-ui-composite.md.'),
    (0x0e7bbb68, 0x0113d67d, '488b05e4e4670d', 3,
     'g_orderedUiSourceArrayB68', 'Static ordered-UI source array candidate; selection depends on title gates. Source: target/handoff-ui-composite.md.'),
    (0x0e7bb968, 0x00022f25, '8b153d8a790e', 2,
     'g_orderedUiSelectedOutputIndex', 'Static: selected output index initialized by AGC path; read after frame setup AL gate to select a color view, not an array pointer. Source: target/handoff-ui-composite.md.'),
    (0x0a3e60e0, 0x03f78e0e, '488d05cbd24606', 3,
     'RetailFrameCleanupVtableA', 'Static slots +0x118 -> 01A1E6E0, +0xD0 -> 01A1E6F0; relocation-backed. Source: target/handoff-frame-cleanup.md.'),
    (0x0a3e64a0, 0x03f78d2d, '488d056cd74606', 3,
     'RetailFrameCleanupVtableB', 'Static slots +0x118 -> 08EE8340, +0xD0 -> 00011550; relocation-backed. Source: target/handoff-frame-cleanup.md.'),
    (0x0abcec34, 0x064d31bc, 'c7056eba6f0401000000', 2,
     'g_streamingDrainFilteredMode', 'Static: dword 1 selects category-filtered drain before 064D31CF; conditionally reset after return. Source: target/handoff-row180-drain.md.'),
    (0x0abcec38, 0x064d31c6, '66c70569ba6f040200', 3,
     'g_streamingDrainRequestedCategory', 'Static: category word written as 2 for the row-180 class-zero geometry request; does not report completion. Source: target/handoff-row180-drain.md.'),
    (0x0e3beef8, 0x08519fe3, '4c89350e4fea05', 3,
     'RendererAggregateTicketRing', 'Static: root of stock aggregate owner; physical lanes 1-7, logical 8-12, ticket table at +0x18. Source: target/handoff-lane-tickets.md.'),
    (0x0b3f4eb8, 0x0252f38e, '488905235bec08', 3,
     'g_postDrainWeatheringEffect', 'Static: full effect object, not just its hash array and count; recipe loop and frame readers require the stock object. Source: target/handoff-row180-weathering.md.'),
    (0x0b3ef9d8, 0x03949b1c, '488905b55eaa07', 3,
     'g_deferredVolumeEffect', 'Static: publication-only exact call admission; existing deferred group keeps precedence. Source: target/handoff-row180-effects2.md.'),
    (0x0b3efa10, 0x03949bb8, '488905515eaa07', 3,
     'g_heightBufferOffsetEffect', 'Static: publication-only exact call admission; existing deferred group keeps precedence. Source: target/handoff-row180-effects2.md.'),
    (0x0e3bec50, 0x002ef38d, '8b05bdf80c0e', 2,
     'g_texAliasPoolFreeListHead', 'Static inference from stock code. Texture alias pool free-list head; equals capacity [0E3BEC44] (0 == 0) because InitializeAgcDeviceState is unported, which trips the INT41 at 01BCB387 on every stock pop. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x0e3bec44, 0x00c82646, '0faf15f7c5730d', 3,
     'g_texAliasPoolCapacity', 'Static inference from stock code. Texture alias pool capacity compared with the free-list head [0E3BEC50] at 01BCAE48. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x0b3f2760, 0x0315ce64, '8b15f6582908', 2,
     'g_c06IndirectLightingVolumeRoot', 'Static inference from stock code. Root stored by the lane-0 01BC6540 call in 04248F00 (3D R32_UINT volume); lane 1 passes it as existing (04249A20). Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x0b3f2770, 0x04249b19, '8b15518c1a07', 2,
     'g_c06IndirectLightingVolumeRootFormat3E', 'Static inference from stock code. Second root (format 0x3E) from 04249B91. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x0b3f05e0, 0x025579ac, '8b052e8ce908', 2,
     'g_c06GridDimensionsPacked', 'Static inference from stock code. Packed grid dimensions (initialised to 0x2000000020 by 062ED910; w=h=[0B3F05E0]>>2, depth uses [0B3F05E4]>>2). Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x0a90e338, 0x04249a44, '0faf0ded486c06', 3,
     'g_c06VolumeSliceCount', 'Static inference from stock code. Slice multiplier (5) written at the end of the 04248F00 builder. Source: target/handoff-survey-stop-r3b-4a.md.'),
    (0x0bf0bfa0, 0x02992dd3, '8905c7915709', 2,
     'g_row180ImEffectObject', "Static inference from stock code. Pointer cell for the CPU effect object of 'im' from 02992DCD (only +0xC80 and +0xCF8 are read). Source: target/handoff-row180-next.md."),
    (0x0bf6ec48, 0x024a2625, '8b051dc6ac09', 2,
     'g_row180InstanceCullingEffectObject', "Static inference from stock code. Pointer cell for 'InstanceCulling' (02996EE2). Source: target/handoff-row180-next.md."),
    (0x0befbc20, 0x02998203, '8905173a5609', 2,
     'g_row180DeferredCubeEffectObject', "Static inference from stock code. Pointer cell for 'deferred_cube' (029981FD). Source: target/handoff-row180-next.md."),
    (0x0bf03040, 0x03186fdb, '8b055fc0d708', 2,
     'g_row180EntityCoarseVoxelizationEffectObject', "Static inference from stock code. Pointer cell for 'EntityCoarseVoxelization' (06480229). Source: target/handoff-row180-next.md."),
    (0x0e3bdd70, 0x0852fa90, '833dd9e2e80500', 2,
     'g_rendererScopeCount', 'Static inference from stock code. Renderer-scope counter decremented under mutex 0E3BDD50 at 064E8D35 (and by rows 188/189/252 job tails); a CPU counter, not a Vulkan fence label. Source: target/census/pending-rows-status.md.'),
    (0x0e3bdd50, 0x0472ccd0, '8d1d7a10c909', 2,
     'g_rendererScopeMutex', 'Static inference from stock code. Mutex guarding the renderer-scope counter 0E3BDD70. Source: target/census/pending-rows-status.md.'),
    (0x0c36c2d8, 0x0354d41d, '8d15b5eee108', 2,
     'g_terrainIndirectionMipDescriptorIndices', 'Static inference from stock code. Six dwords for the current recipe, filled at 03DEB6D2..03DEB733 and bound as a constant at 0354D41C..D452. Source: target/handoff-row181-terrain5.md.'),
    (0x0c36c2a6, 0x0354a541, '0fb7055e1de208', 3,
     'g_terrainPageTableSemanticSlot', 'Static inference from stock code. Nonzero u16 selects ctx+39C0+8*(semantic>>2) at 0354A541. Source: target/handoff-row181-terrain5.md.'),
    (0x0c36c2c0, 0x0354d30e, '803dabefe10801', 2,
     'g_terrainIndirectionClearPending', 'Static inference from stock code. Set to 1 by 03DEB838; gate of the paged clear at 0354D30E; pending byte cleared at 0354D6C6. Source: target/handoff-row181-terrain5.md.'),
    (0x0c36c290, 0x0354a58b, '8b1dff1ce208', 2,
     'g_terrainVirtualTextureEffectCell', 'Static inference from stock code. terrain_virtual_texture effect cell read at 0354A58A (selector C36C299, variation 1). Source: target/handoff-row181-terrain5.md.'),
    (0x0c373100, 0x0354a112, '803de78fe20800', 2,
     'g_terrainWarmupDoneByte', 'Candidate role (inference). Candidate role: zero selects the cold warmup arm at 0354A300. Source: target/handoff-row181-terrain5.md.'),
    (0x0c373101, 0x011f5060, '803d9ae0170b01', 2,
     'g_terrainCallbackEnableByte', 'Static inference from stock code. Enable byte checked by 011F5060 before 0354A0F0. Source: target/handoff-row181-terrain5.md.'),
    (0x0c36b91c, 0x0354b1e4, '8b053207e208', 2,
     'g_terrainPageJobCount', 'Static inference from stock code. Page job count; 0354B350..B35E jumps to the paged clear when zero. Source: target/handoff-row181-terrain5.md.'),
    (0x0c36ba08, 0x0354caf8, '8b150aefe108', 2,
     'g_terrainBCPageRoot', 'Static inference from stock code. BA08 destination of the atlas-to-BC page copy (width >= 264 gate at 037455F4). Source: target/handoff-row181-terrain5.md.'),
    (0x0c36ba60, 0x0354a44a, '8b051016e208', 2,
     'g_terrainPageTableRawBuffer', 'Static inference from stock code. BA60 raw-storage descriptor published into its semantic slot (393,216-byte range in the fixture); BA58 is the root. Source: target/handoff-row181-terrain5.md.'),
    (0x0c36ba28, 0x041ea567, '1115bb141808', 2,
     'g_terrainAtlasBacking', 'Candidate role (inference). Candidate role TerrainAtlasBacking. Source: tools/ida/ps5_wave2_remaining.md.'),
    (0x0c36c2d0, 0x0354d3a3, '8b0527efe108', 2,
     'g_terrainPagedImageOwner', 'Candidate role (inference). Candidate role TerrainPagedImageOwner (per-mip vector at C2D0). Source: tools/ida/ps5_wave2_remaining.md.'),
    (0x09eb9368, 0x01a24288, '8d15da504908', 2,
     'g_uiMaterialTechniqueKeys', 'Static inference from stock code. Row -> technique name hash table (row 196 = 0x240C0775 SF_BatchTexTG; hash h=1025*(t[c]+h), h^=h>>6, then *9, ^>>11, *32769 over byte table 09EB82D0). Source: target/handoff-ui-restore-3.md.'),
    (0x09ebbf90, 0x01a239b1, '8d0dd9854908', 2,
     'g_uiMaterialEffectIndex', 'Static inference from stock code. Row-100 indexed HAL effect-cache index (dword_9EBBF90[96] = 1 for SF_BatchTexTG). Source: target/handoff-ui-restore-3.md.'),
    (0x09eaafd0, 0x00515ac3, '8d0d07559909', 2,
     'g_uiRecipePairTable', 'Static inference from stock code. Recipe pair table; index 9 = (145, 101) for SF_BatchTexTG. Source: target/handoff-ui-restore-3.md.'),
    (0x09eb82d0, 0x00198e55, '8d3d75f4d109', 2,
     'g_uiNameHashByteTable', "Static inference from stock code. Byte table of the title's name hash (reproduces SF_TexTG 0x7B280C1D, SF_Solid 0x3B987BEE). Source: target/handoff-ui-restore-3.md."),
    (0x0e7c1a30, 0x00505c67, '8d35c3bd2b0e', 2,
     'g_identityTransformRows2x4', 'Static inference from stock code. Identity transform rows used by the typed-surface quad draw; init 051B3250. Source: target/handoff-ui-restore-2.md.'),
    (0x0e389002, 0x08505872, 'c7058637e8050000c5fd', 2,
     'g_colorStateKeyTable', 'Static inference from stock code. Colour-state key table (id*0x44); odd address, may be inside an item. Source: target/handoff-menu-providers.md.'),
    (0x0e385e9a, 0x0850543d, 'c705530ae8050000c561', 2,
     'g_depthStencilStateKeyTable', 'Static inference from stock code. Depth-stencil key table (id*0x18); odd address. Source: target/handoff-menu-providers.md.'),
    (0x0dcdbca0, 0x0283e137, '8b3d63db490b', 2,
     'g_retailStartupScheduler', 'Static inference from stock code. Published startup scheduler S: S+0x3C row count, +0x40 row pointer array, +0x48 outer word, +0x50 event, +0x98 event counters (count +0xA8), +0xB0 counted remaining total, +0x5A8 embedded join record. Initialised at 08ADC6B6. Observed S=0x10050312a0 (process VA, not ELF) in both snapshots; 253 rows, r3c-survey2 108 pending (92/108/126 claimed), r4-survey2 10 pending (179 claimed). Pending-row table and lower-bound graph: handoff-blocked-jobs.md. Source: target/census/pending-rows-status.md.'),
    (0x0dcf432d, 0x037ca100, '803d26a2520a00', 2,
     'g_mountedStartupResourcesReadyByte', 'Static inference from stock code. Byte spun on with usleep(1000) by 0449DFF0 until it equals 1. Source: target/handoff-blocked-jobs.md.'),
    (0x0e7c42a0, 0x0229609b, '8b1dffe1520c', 2,
     'g_retailMountedResourceRecords', 'Static inference from stock code. Table of 192-byte resource records (kinds 217 and 218) walked by the row 108 job. Source: target/handoff-blocked-jobs.md.'),
    (0x0e0ef970, 0x0001be46, '8b35243b0d0e', 2,
     'g_retailPooledSemaphoreHandles', "Static inference from stock code. Table of 126 pooled sceKernelCreateSema('sema',1,0,0x7FFF) handles used by 00E8C1F0. Source: target/handoff-blocked-jobs.md."),
    (0x0dcec710, 0x008c978b, '833d7e2f420d0d', 2,
     'g_retailGameState', 'Candidate role (inference). Candidate role: game state dword logged by MENU_GAME_STATE (0449A4A3). Source: target/handoff-menu-milestone.md.'),
    (0x0af92ad8, 0x031b6bd6, '803dfbbedd0701', 2,
     'g_menuSlideshowActiveByte', 'Candidate role (inference). Candidate role: byte != 1 means slideshow inactive (031B6BD6). Source: target/handoff-menu-milestone.md.'),
    (0x0afaee19, 0x0472ccf6, 'c6051c21880600', 2,
     'g_transientHandoffRequestByte', 'Static inference from stock code. CPU handshake request raised by 05309A00 in job 0472CCC0 and cleared at 0472CCF6. Source: target/handoff-row-completion.md.'),
    (0x0afaedf0, 0x0113c8e6, '0fb10d0325e709', 3,
     'g_transientHandoffState', 'Static inference from stock code. Admission state 0/1/2/3 (0->1 job, 1->2 regular callback 0113C8E5, 2->3 CAS at 0113D61B, 3->0 at 0472CD10). Source: target/handoff-row-completion.md.'),
    (0x0e3bf118, 0x00000098, '8b0d7af03b0e', 2,
     'g_gpuLabelBase', 'Static inference from stock code. Stock physical label base *[0E3BF118]+0x00 (lane stride 0x20); labels are engine GPU labels, not scheduler events. Source: target/handoff-row-completion.md.'),
    (0x0e3bed00, 0x000a5c2f, '8d05cb90310e', 2,
     'g_gpuLabelLastIssued', 'Candidate role (inference). Candidate role: last-issued label counter in the frame-completion ledger. Source: target/census/pending-rows-status.md.'),
    (0x0d0b5510, 0x01bc4fdc, '833d2d054f0b00', 2,
     'g_ambientTypedGridListRoot', 'Candidate role (inference). Ambient typed grid list root (created by 01BC4E90). Source: target/handoff-ambient-compute.md.'),
    (0x0d0b5518, 0x01bc504a, 'ff35c8044f0b', 2,
     'g_ambientTypedGridArgsRoot', 'Candidate role (inference). Ambient typed grid args root. Source: target/handoff-ambient-compute.md.'),
    (0x0d0b5520, 0x01bc4f36, '8b35e4054f0b', 2,
     'g_ambientTypedGridOutputRoot', 'Candidate role (inference). Ambient output root; UAV default alias of the D0B54E8 backing, format 0x0A, 7 layers (01BC4F04..4F3C). Source: target/handoff-ambient-wire.md.'),
    (0x0d0b54a8, 0x02d75a93, '8d350ffa330a', 2,
     'g_ambientUniformUploadBacking', 'Candidate role (inference). Destination of the 0x120-byte ambient upload at 03184BFE (0026A900). Source: target/handoff-ambient-wire.md.'),
    (0x0d0b54e8, 0x01bc4eeb, '8b15f7054f0b', 2,
     'g_ambientOutputDescriptorBacking', 'Candidate role (inference). Backing whose descriptor width >> mip gates the live upload capture. Source: target/handoff-ambient-wire.md.'),
    (0x0be45a28, 0x0164f81e, '8b0504627f0a', 2,
     'g_ambientSkyInputTexture', 'Candidate role (inference). Sky input texture (+0x710 of the table), created at 06418AEA..B8B format 0x1A. Source: target/handoff-ambient-wire.md.'),
    (0x0be3ce20, 0x0020768c, '8d358e57c30b', 2,
     'g_ambientEngineBlock', 'Candidate role (inference). Engine block with words +0xADC/+0xAE0/+0xB10 (table +0xB60). Source: target/handoff-ambient-wire.md.'),
    (0x0c032c40, 0x0091d57a, '8d0dc056710b', 2,
     'g_ambientCameraConstantPool', 'Candidate role (inference). Pool indexed 0x7FC*(tls[-0x144]+tls[-0x3F8]) (table +0x80, word +0x728). Source: target/handoff-ambient-wire.md.'),
    (0x0bf2af40, 0x0134f7ef, '833d4ab7bd0a00', 2,
     'g_billboardInstances', 'Candidate role (inference). Billboard instances (inference). Source: target/handoff-billboard-readers.md.'),
    (0x0bf2af84, 0x0350815d, '833d202ea20800', 2,
     'g_billboardCount', 'Candidate role (inference). Billboard count (inference). Source: target/handoff-billboard-readers.md.'),
    (0x0bdb7ae3, 0x03232ad0, '803d0c50b80801', 2,
     'g_rendererAccelerationBuildEnabled', 'Candidate role (inference). Acceleration build enable byte (inference). Source: target/handoff-billboard-readers.md.'),
    (0x0bf1a400, 0x00931dc0, '8b0d3a865e0b', 2,
     'g_packedTargetWritableCompanionA', 'Candidate role (inference). Packed-target writable companion global (from 042375C5 -> 01BC9780). Source: target/handoff-refusals-r3.md.'),
    (0x0bf1a408, 0x002278a3, '8b3d5f2bcf0b', 2,
     'g_packedTargetWritableCompanionB', 'Candidate role (inference). Packed-target writable companion global. Source: target/handoff-refusals-r3.md.'),
    (0x0af0ad7c, 0x0113be3c, '110d3aefdc09', 2,
     'g_fadeEnableGate', 'Static inference from stock code. Fade gate [0AF0AD7C] > 0 read by 08C10070 (RetailFadeDraw). Source: target/handoff-ui-composite.md.'),
    (0x0af0ad78, 0x01751798, '8905da957b09', 2,
     'g_fadeColorRgb', 'Static inference from stock code. Fade rgb read by 08C10070. Source: target/handoff-ui-composite.md.'),
    (0x0af0ad80, 0x0113be0c, '803d6defdc0900', 2,
     'g_fadeBlendId', 'Candidate role (inference). Fade blend id cell. Source: target/handoff-ui-composite.md.'),
)

# Only established scalar widths and fixed array shape. Existing explicit types are kept;
# incomplete or context-relative object layouts are documented at their byte-pinned uses.
WAVE3_TYPES = {
    0x0ABCEC34: 'unsigned int value;',
    0x0ABCEC38: 'unsigned short value;',
    0x0C36C2D8: 'unsigned int value[6];',
    0x0C36C2A6: 'unsigned short value;',
    0x0C36C2C0: 'unsigned char value;',
    0x0C373100: 'unsigned char value;',
    0x0C373101: 'unsigned char value;',
    0x0DCF432D: 'unsigned char value;',
    0x0AF92AD8: 'unsigned char value;',
    0x0AFAEE19: 'unsigned char value;',
    0x0AFAEDF0: 'unsigned int value;',
    0x0E3BDD70: 'unsigned int value;',
    0x0DCEC710: 'unsigned int value;',
}

# data rows: (ELF VA, RIP reference VA, reference instruction bytes, disp32 offset, role, note)

_CODE_ROWS = {ea: (role, bytes.fromhex(raw), note) for ea, role, raw, note in WAVE3_CODE}
_DATA_ROWS = {
    ea: (ref, bytes.fromhex(raw), disp, role, note)
    for ea, ref, raw, disp, role, note in WAVE3_DATA
}
if len(_CODE_ROWS) != len(WAVE3_CODE) or len(_DATA_ROWS) != len(WAVE3_DATA):
    raise ValueError('Duplicate wave 3 row')
if set(_CODE_ROWS) & set(_DATA_ROWS):
    raise ValueError('Wave 3 code and data rows overlap')
if len(_CODE_ROWS) + len(_DATA_ROWS) > 400:
    raise ValueError('Wave 3 is capped at 400 addresses')


def sha256_file(path):
    """Stream a file digest so the 1.6 GB database never has to fit in memory."""
    import hashlib

    digest = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 24), b''):
            digest.update(chunk)
    return digest.hexdigest()


def run(mode, expected_db, receipt):
    """Apply or verify only this batch; the receipt compares exact persisted state."""
    import json
    import mmap
    import struct
    from pathlib import Path

    import ida_auto
    import ida_bytes
    import ida_idaapi
    import ida_loader
    import ida_name
    import ida_nalt
    import ida_segment
    import ida_typeinf

    verify = mode == 'verify'
    if mode not in ('apply', 'verify'):
        raise ValueError(f'Unsupported mode {mode}')
    database = Path(ida_loader.get_path(ida_loader.PATH_TYPE_IDB)).resolve()
    if database != Path(expected_db).resolve():
        raise ValueError(f'Unexpected database {database}')
    receipt = Path(receipt)
    prior = json.loads(receipt.read_text(encoding='utf-8')) if verify else None
    db_before = sha256_file(database)
    expected_db_digest = prior['db_sha256_after'] if verify else EXPECTED_DB_SHA256
    if db_before != expected_db_digest:
        raise ValueError(f'Unexpected database digest {db_before}')
    ida_auto.auto_wait()
    if ida_nalt.retrieve_input_file_sha256().hex() != EXPECTED_SHA256:
        raise ValueError('Unexpected IDA input ELF digest')
    elf_path = Path(__file__).resolve().parents[2] / '_decomp/ps5-retail/eboot.elf'
    if sha256_file(elf_path) != EXPECTED_SHA256:
        raise ValueError('Unexpected disk ELF digest')
    mapping = {}
    annotations = {}
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        header = struct.unpack_from('<16sHHIQQQIHHHHHH', elf)
        loads = [p for i in range(header[10]) if (p := struct.unpack_from(
            '<IIQQQQQQ', elf, header[5] + i*header[9]))[0] == 1]

        def check_original(ea, original):
            end = ea + len(original)
            offset = ea + 0x4000
            if not any(flags & 1 and va <= ea and end <= va + size and off - va == 0x4000
                       for _, flags, off, va, _, size, _, _ in loads):
                raise ValueError(f'Not in ELF executable file mapping: {ea:#x}')
            if (ida_loader.get_fileregion_offset(ea) != offset or
                    ida_loader.get_fileregion_offset(end-1) != end-1+0x4000 or
                    ida_loader.get_fileregion_ea(offset) != ea):
                raise ValueError(f'Unexpected IDA ELF VA mapping at {ea:#x}')
            if elf[offset:offset+len(original)] != original or ida_bytes.get_bytes(ea, len(original)) != original:
                raise ValueError(f'Unexpected original bytes at {ea:#x}')
            return {'file_offset': f'{offset:#x}', 'original': original.hex()}

        for ea, (role, original, note) in _CODE_ROWS.items():
            mapping[ea] = check_original(ea, original)
            annotations[ea] = (role, note)
        for ea, (reference, original, disp, role, note) in _DATA_ROWS.items():
            ref_map = check_original(reference, original)
            seg = ida_segment.getseg(ea)
            if not seg or not any(va <= ea < va + mem for _, _, _, va, _, _, mem, _ in loads):
                raise ValueError(f'Missing ELF VA mapping at {ea:#x}')
            zero_fill = any(va + size <= ea < va + mem for _, _, _, va, _, size, mem, _ in loads)
            if zero_fill:
                if ida_loader.get_fileregion_offset(ea) != -1:
                    raise ValueError(f'Unexpected IDA file backing for zero-fill at {ea:#x}')
            elif ida_loader.get_fileregion_offset(ea) != ea + 0x4000:
                raise ValueError(f'Unexpected IDA file mapping for file-backed data at {ea:#x}')
            if reference + len(original) + struct.unpack_from('<i', original, disp)[0] != ea:
                raise ValueError(f'Unexpected RIP-relative data address at {reference:#x}')
            mapping[ea] = {'zero_fill': zero_fill, 'reference': f'{reference:#x}', **ref_map}
            annotations[ea] = (role, note)

    prior_conflicts = {c['ea'] for c in prior['conflicts']} if verify else set()
    tails = {}
    planned_names = {}
    conflicts = []
    preserved = {}
    expected_lines = {}
    rows = {}
    for ea, (role, note) in sorted(annotations.items()):
        flags = ida_bytes.get_flags(ea)
        current = ida_name.get_name(ea)
        if ida_bytes.is_tail(flags):
            head = ida_bytes.get_item_head(ea)
            conflicts.append({'ea': f'{ea:#x}', 'role': role, 'kind': 'item-tail', 'head': f'{head:#x}'})
            line = f'+{ea-head:#x} ({ea:#x}): {role}. {note}'
            expected_lines.setdefault(head, []).append(line)
            rows[f'{ea:#x}'] = {'role': role, 'evidence_line': line, **mapping[ea]}
            tails[ea] = head
            continue
        if not current or ida_bytes.has_dummy_name(flags):
            if verify and f'{ea:#x}' not in prior_conflicts:
                raise ValueError(f'Missing meaningful name at {ea:#x}')
            if not verify:
                owner = ida_name.get_name_ea(ida_idaapi.BADADDR, role)
                if owner not in (ida_idaapi.BADADDR, ea) or role in planned_names.values():
                    conflicts.append({'ea': f'{ea:#x}', 'role': role, 'kind': 'name-collision',
                                      'owner': f'{owner:#x}'})
                else:
                    planned_names[ea] = role
        else:
            preserved[f'{ea:#x}'] = current
            if current not in (role, f'plt_{role}_{ea:x}'):
                conflicts.append({'ea': f'{ea:#x}', 'role': role, 'kind': 'existing-name-differs',
                                  'current': current})
        expected_lines.setdefault(ea, []).append(f'{role}. {note}')
        rows[f'{ea:#x}'] = {'role': role, 'evidence_line': f'{role}. {note}', **mapping[ea]}

    planned_comments = {}
    for head, lines in expected_lines.items():
        old = ida_bytes.get_cmt(head, True) or ''
        old_lines = old.splitlines()
        missing = [line for line in dict.fromkeys(lines) if line not in old_lines]
        if missing:
            if verify:
                raise ValueError(f'Missing repeatable annotation at {head:#x}: {missing[0]}')
            planned_comments[head] = '\n'.join(filter(None, [old, *missing]))
    planned_types = {}
    preserved_types = {}
    for ea, decl in WAVE3_TYPES.items():
        if ea not in _DATA_ROWS:
            raise ValueError(f'Type is missing a byte-pinned data row at {ea:#x}')
        if ea in tails:
            continue
        old_type = ida_typeinf.tinfo_t()
        if ida_nalt.get_tinfo(old_type, ea):
            if not verify:
                preserved_types[f'{ea:#x}'] = str(old_type)
            continue
        if verify:
            raise ValueError(f'Missing persisted type at {ea:#x}')
        new_type = ida_typeinf.tinfo_t()
        if not ida_typeinf.parse_decl(new_type, None, decl, ida_typeinf.PT_SIL):
            raise ValueError(f'Cannot parse type at {ea:#x}: {decl}')
        planned_types[ea] = new_type
    for ea, name in planned_names.items():
        if not ida_name.set_name(ea, name, ida_name.SN_NOWARN):
            raise ValueError(f'Unable to name {ea:#x} as {name}')
    for ea, tif in planned_types.items():
        if not ida_typeinf.apply_tinfo(ea, tif, ida_typeinf.TINFO_DEFINITE):
            raise ValueError(f'Unable to apply type at {ea:#x}')
    for ea, comment in planned_comments.items():
        if not ida_bytes.set_cmt(ea, comment, True) or ida_bytes.get_cmt(ea, True) != comment:
            raise ValueError(f'Unable to annotate {ea:#x}')
    for ea in annotations:
        head = tails.get(ea, ea)
        rows[f'{ea:#x}']['head'] = f'{head:#x}'
        rows[f'{ea:#x}']['name'] = ida_name.get_name(head)
        rows[f'{ea:#x}']['repeatable_comment'] = ida_bytes.get_cmt(head, True)
        if ea in WAVE3_TYPES:
            tif = ida_typeinf.tinfo_t()
            rows[f'{ea:#x}']['type'] = str(tif) if ea not in tails and ida_nalt.get_tinfo(tif, ea) else None
    snapshot = {'database': database.as_posix(), 'elf_sha256': EXPECTED_SHA256, 'rows': rows}
    if verify:
        if snapshot != prior['snapshot']:
            mismatches = [ea for ea in rows if rows[ea] != prior['snapshot']['rows'].get(ea)]
            raise ValueError(f'Reopened snapshot differs from apply snapshot: {mismatches}')
        receipt.with_suffix('.verified.json').write_text(json.dumps({
            'snapshot': snapshot, 'db_sha256': db_before}, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 3 verified exact reopened names, repeatable comments and ELF mappings for {len(rows)} addresses')
    else:
        if not ida_loader.save_database(str(database), 0):
            raise RuntimeError(f'Unable to save {database}')
        receipt.write_text(json.dumps({
            'db_sha256_before': db_before,
            'db_sha256_after': sha256_file(database),
            'snapshot': snapshot,
            'named': {f'{ea:#x}': role for ea, role in planned_names.items()},
            'preserved_names_kept': preserved,
            'typed': {f'{ea:#x}': str(tif) for ea, tif in planned_types.items()},
            'preserved_types': preserved_types,
            'conflicts': conflicts,
            'comment_heads_updated': len(planned_comments),
        }, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 3 applied and saved {len(rows)} addresses ({len(planned_names)} newly named, {len(conflicts)} conflicts listed)')


def main():
    import traceback

    import ida_loader
    import ida_pro
    import idc

    status = 1
    try:
        run(*idc.ARGV[1:])
        status = 0
    except Exception:
        traceback.print_exc()
    finally:
        # Apply already explicitly saved; verify must not save anything.
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
        ida_pro.qexit(status)


if __name__ == '__main__':
    main()
