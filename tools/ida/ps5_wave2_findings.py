"""Byte-guarded ELF-VA findings: wave 2 (survey stops, scene targets, B2-B5, UI/fade, readers).

Headless arguments: apply|verify <exact-db.i64> <apply-receipt.json>.
Rows come from the target/handoff-*.md IDA queues; every code row is guarded by the first six
original bytes in the ELF and the IDA database, every data row by a byte-backed RIP-relative
reference in the ELF. Roles marked 'Static inference' or 'Candidate role' are inferences, not
witnessed edges; 'Observed in boot' rows name sites a boot actually stopped at.

Policy (same as wave 1c): a dummy or absent name is set. An existing name is preserved and the
role is recorded as a repeatable-comment alias. Name collisions, existing-name conflicts and
mid-instruction (tail) addresses are listed in the apply receipt; tails get the comment on the
item head with a '+off' prefix and are never renamed. Apply checks the database digest before any
change and saves once; verify reopens the saved database, checks its digest and exact persisted
state, and never saves.
"""

EXPECTED_DB_SHA256 = '4ffeb35d2785188334e8a79073ce2975992e73f3e646c316597daad77c109c48'
EXPECTED_SHA256 = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'

# (ELF VA, role, first six original bytes, evidence note)
WAVE2_CODE = (
    (0x04236b30, 'BuildSceneRenderTargets', '554889e54157',
     'Static inference from stock code. Creates the half-resolution RGBA16F transient pair and the scene groups; witnessed by the earlier scene-group boot via 0449C3D3 -> 04236AE0, 04236B10 -> 04236B30. Source: target/handoff-survey-stop1.md, handoff-survey-stops3-7.md.'),
    (0x04236c3c, 'PublishSceneTransientHalfPairSlot0', 'c4c178110748',
     'Observed in boot. Survey stop 1 (staged PE 100BE3AA) is the reject UD2 of the install_transient_transition thunk here: replays vmovups [r15],xmm0 (zero clear). Half-pair ordinal 0, store of the 0386A690 wrapper into 0BF1A4F0. Refusal was a registry-ID assumption (ID is a 01BCB3A0 free-list index), fixed in the Rust owner. Source: target/handoff-survey-stop1.md.'),
    (0x04236c7b, 'PublishSceneTransientHalfPairSlot1', '66b801006689',
     'Observed in boot. Survey stop 2 (staged PE 100BE614), same installer and thunk family as 04236C3C, ordinal 1 (store into 0BF1A4F8). Stop 2 on its own is fall-through fallout of skipping stop 1, not independent evidence. Source: target/handoff-survey-stop1.md.'),
    (0x0386a690, 'CreateKeyedTransientAttachment', '554889e54157',
     'Static inference from stock code. Inference of role: called as (key, desc, clear, flags=0x28) from the scene and B2-B5 factories, returns the CPU wrapper that the Rust owners publish over. Name is a candidate role. Source: target/handoff-survey-stop1.md, handoff-survey-stop-r3-1.md.'),
    (0x040d4180, 'KeyedTransientBackingArm', '554889e54157',
     'Static inference from stock code. Keyed arm of the transient creator; assigns the registry ID through 01BCB3A0 and queues auxiliary view and descriptor requests (E3D1F08/E3D1F18). Name is a candidate role. Source: target/handoff-survey-stop1.md, handoff-prim-keyedtarget.md.'),
    (0x01bcb3a0, 'AllocateBackingRegistryIdFromFreeList', '554889e54157',
     'Static inference from stock code. Pops the tagged free list (0E3B51E8, lock cmpxchg at 01BCB418) and stores the ID at backing+0x12 (01BCB42B). The ID depends on allocation/retirement order and must not be used as a record ordinal. Source: target/handoff-refusals-r3.md.'),
    (0x0532d630, 'B2B5_TransientHashFactory', '554889e54157',
     'Observed in boot. B2-B5 hash-keyed transient attachment factory; survey stop r3-1 refusal was inside the publish thunk for its second 0386A690 call. Fixed hash 625DE99A, 994x624, passes B2..B3 from 040A789D. Source: target/handoff-survey-stop-r3-1.md, handoff-refusals-r3.md.'),
    (0x0532d82a, 'B2B5_CompanionColorFactoryCall', 'e861ce53fe48',
     'Observed in boot. Second 0386A690 call in 0532D630: fixed companion color (format 0x57, record ordinal 2), usage 0x28. Entry+30h, not entry+38h. Source: target/handoff-refusals-r3.md.'),
    (0x0532d83a, 'StoreB2B5CompanionColorWrapper', '49894728b800',
     'Observed in boot. Staged jump enters the publish thunk (PE 100C3FF0, reject UD2 100C425A = survey stop r3-1). Stores RAX at [r15+28h]. Existing meaningful name, if any, is kept; fixed-key/ID evidence is in the Rust owner fix. Source: target/handoff-refusals-r3.md.'),
    (0x0532d873, 'CallB2B5OptionalFactory', 'e818ce53fe48',
     'Static inference from stock code. Optional dynamic-key factory call; skipped on the fixed path because R9B=0 (0532D848). Seeing it in survey seq 2 is skip fallout. Source: target/handoff-refusals-r3.md.'),
    (0x0532d889, 'StoreB2B5OptionalFactoryWrapper', '49894708488d',
     'Observed in boot. Second thunk of the same installer (PE 100C425C, reject 100C44C8); not an independent stop. Skipping the first UD2 by +2 lands in this thunk prologue. Source: target/handoff-survey-stop-r3-1.md.'),
    (0x0532d8e0, 'CallB2B5FixedDepthFactory', 'e8abcd53fe48',
     'Static inference from stock code. Inference from handoff: keyed depth created after null optional store, stored at entry+20h (0532D8F0). Not witnessed after the refusal fix. Source: target/handoff-refusals-r3.md.'),
    (0x0532d96c, 'StoreB2B5SecondColorAttachment', 'e81fcd53fe48',
     'Static inference from stock code. Fixed second color attachment, record ordinal 4 (entry+38h). The old RECORDS[id-1] lookup wrongly selected this for the ID-4 companion. Source: target/handoff-refusals-r3.md.'),
    (0x04237561, 'CallCreateRetailStartupPackedColorTarget', 'e82a3163ff48',
     'Static inference from stock code. Secondary tinted-shadow MRT (key 00540036, format 56/A8 A1R5G5B5). Deliberate native gate: the scene bridge returns 0 and the stock null continuation 042375D1 runs. Source: target/handoff-refusals-r3.md.'),
    (0x042375c5, 'CallCreatePackedColorTargetWritableCompanion', 'e8b62199fd48',
     'Static inference from stock code. Same-backing writable companion (-> 01BC9780, globals 0BF1A400/408); unlowered. Source: target/handoff-refusals-r3.md.'),
    (0x064e6b70, 'RetireRetailSceneRenderTargets', '554889e54156',
     'Observed in boot. Survey stops 3-7 all lie inside this function (064E6B70..064E84D1); single IDA caller 064DE2D2 in CRenderer shutdown 064DAA70. Cleanup family, not menu reach. Source: target/handoff-survey-stops3-7.md.'),
    (0x064e70d1, 'RetireRetailReconstructionDepthPrimary', '488b1d5033a3',
     'Static inference from stock code. Releases primary 0BF1A428 (producer 042385FF, depth format 14, usage 148) before the alias stop at 064E78BC. Source: target/handoff-survey-stops3-7.md.'),
    (0x064e71b1, 'ReadRetailWritableSceneMipsForRetirement', '488b1d8832a3',
     'Observed in boot. Survey stop (PE 064F71B1). Reads mip-0 alias 0BF1A440; mip 1 0BF1A448, sampled chain 0BF1A438; producer 04238767 format 29, two mips. Source: target/handoff-survey-stops3-7.md.'),
    (0x064e78bc, 'RetireRetailReconstructionDepthAliases', '488b3d353321',
     'Observed in boot. Survey stop (PE 064F78BC). Loads sampled alias 0D6FABF8 then retires three attachment alias variants; the RAX canary is not an alias token. Source: target/handoff-survey-stops3-7.md.'),
    (0x064e8074, 'ReadRetailFirstHalfSizeSceneTargetForRetirement', '488b1d3523a3',
     'Observed in boot. Survey stop (PE 064F8074). Reads first half-size primary 0BF1A3B0 (producer 04237433, format 2A) plus storage 0BF1A3B8 and sampled 0BF1A3C0. Source: target/handoff-survey-stops3-7.md.'),
    (0x064daa70, 'ShutdownRetailCRenderer', '554889e54157',
     'Static inference from stock code. Inference: only 064DB8D9 clears 0BF0FEE8 and the three shutdown registrars 037D4110/5290/5980 call it. Existing ModeTwo name at 064D2A90 covers init only. Source: target/handoff-crenderer-init.md.'),
    (0x064de2d2, 'CallRetireRetailSceneRenderTargets', 'e8998800004c',
     'Static inference from stock code. Single IDA caller of 064E6B70 inside the CRenderer shutdown 064DAA70. Source: target/handoff-survey-stops3-7.md.'),
    (0x08c10070, 'RetailFadeDraw', '554889e54157',
     'Static inference from stock code. Fade fill; lowered natively when TLS-0x28 context is null: gate [0AF0AD7C] > 0, alpha trunc(f*255+0.5), rgb [0AF0AD78], 4-corner strip on default_pos_cpv pass 0. Not observed on a menu frame. Source: target/handoff-ui-composite.md.'),
    (0x018e4600, 'RunRetailOrderedUiWalker', '554889e54157',
     'Static inference from stock code. Candidate role (inference): saves walker arg, 018E4CB0(0) result and the 0E7BBAAC snapshot; calls 02F5F0C0 only through the gates at 018E4750/018E4826. Source: target/handoff-ui-hdr.md, handoff-ui-composite.md.'),
    (0x018e4750, 'OrderedUiPostRangeOutputPolicyGate', '807dd0007514',
     'Static inference from stock code. low8(walker_arg)==0 && ((u8[0E7BBAAC]|u8[0E7BBBB4])&1) enters the post-range path at 018E47F7. Closed for the retained single-output SDR config (static conclusion, not an observed traversal). Source: target/handoff-ui-hdr.md.'),
    (0x018e4826, 'OrderedUiSecondarySnapshotVeto', '807dd6007427',
     'Static inference from stock code. ui_predicate != 0 && (cached_secondary & 1) == 0 allows source selection; 018E4832 compares the live secondary byte for the alternate array arm. Source: target/handoff-ui-hdr.md.'),
    (0x018e484e, 'CallRetailHdrCompositeAlt', 'e86da8670180',
     'Static inference from stock code. Name RetailHdrCompositeAlt_018E484E: call to 02F5F0C0 with null destination. Reaches CS_BLIT_UI_SDR_TO_BACKBUFFER (HDR output blit, technique/pass 28), NOT the regular SDR default_pos_cpv_tex composite at 0113D213. Not lowered, op 6 refuses with a focused UD2. Source: target/handoff-ui-composite.md, handoff-ui-hdr.md.'),
    (0x02f5f0c0, 'RenderRetailLateImSelectorComposite', '554889e54157',
     'Static inference from stock code. Candidate role: callee of 018E484E; 02F5F3ED/F3FE require u8[0E7BBBB4]==1 for late im selector 5 graphics draw. Source: target/handoff-ui-hdr.md.'),
    (0x02f5f3ed, 'CheckHdrOutputEnableForImSelector5', '803dc0c7850b',
     'Static inference from stock code. Requires u8[0E7BBBB4]==1 else branches to 02F5F6B3. Source: target/handoff-ui-hdr.md.'),
    (0x03f712dc, 'PublishAppHdrPolicyByte', '8805d2a8840a',
     'Static inference from stock code. Direct store of the HDR output byte 0E7BBBB4 inside app color policy 03F71250 (HDR arm needs capability nonzero and color[+0x1c]==1). Source: target/handoff-ui-hdr.md.'),
    (0x0851c7d2, 'PublishConsoleDeviceHdrByte', '8805dcf32906',
     'Static inference from stock code. Direct store of 0E7BBBB4 inside original device init 08517CA0; native path reroutes the call at 0854399C so this is not executed. Source: target/handoff-ui-hdr.md.'),
    (0x02f66f80, 'AcquireRetailTemporarySurface', '554889e54157',
     'Static inference from stock code. Temporary surface acquisition used by the ordered UI restore. Source: target/handoff-ui-restore-2.md.'),
    (0x0050c0f0, 'PushRetailRenderTargetEntry', '554889e54157',
     'Static inference from stock code. Flag 8 = temporary group; 0050CB8E is the ctx reset arm. Entry layout: -0x340 surface, -0x34 flags. Source: target/handoff-ui-restore-2.md.'),
    (0x00510d00, 'PopRetailRenderTargetEntry', '554889e54157',
     'Static inference from stock code. Counterpart of 0050C0F0; restore block begins at 00510DE9. Source: target/handoff-ui-restore-2.md.'),
    (0x00510de9, 'RestoreRetailRenderTargetContextBlock', '4c8bbb580200',
     'Static inference from stock code. Ctx restore block up to 0051122D (CPU part). Source: target/handoff-ui-restore-2.md.'),
    (0x08d091c0, 'DrawRetailTypedSurfaceQuad', '554889e54157',
     'Static inference from stock code. Typed-surface quad draw used by the restore path; identity transform rows at 0E7C1A30 (init 051B3250). Source: target/handoff-ui-restore-2.md.'),
    (0x034668a0, 'SetLegacyCtxTransform', '488b07488d0d',
     'Static inference from stock code. Writes the legacy ctx transform; 01A1FA70 reads ctx +0x2A0..+0x2BC as an affine. Source: target/handoff-ui-restore-2.md.'),
    (0x022ed9f0, 'BindRetailRenderTargetBacking', '554889e54157',
     'Static inference from stock code. Holder +0x18 backing, +0x28 texture, +0x20..+0x34 rects. Source: target/handoff-ui-restore-2.md.'),
    (0x0008df30, 'RendererDrawIndexed', '554889e54157',
     'Static inference from stock code. Reader draw sink; ctx +121D8 linked pass, +1222D primitive, +124C8 index object, +49064 index shift, +49068 draw modifier. Source: target/handoff-reader-draws.md, handoff-menu-providers.md.'),
    (0x0006e830, 'RendererDrawAuto', '554889e54157',
     'Static inference from stock code. Reader draw sink for auto draws; shares the context fields of RendererDrawIndexed. Source: target/handoff-reader-draws.md.'),
    (0x0026a900, 'RendererCopyRegion', '554889e54157',
     'Static inference from stock code. Shared copy entry; src kind 1 -> sceAgcDcbDmaData. Same entry as the atlas-to-BC page copy from 03745721. Source: target/handoff-reader-draws.md, handoff-row181-terrain4.md.'),
    (0x00129bb0, 'FlushRetailPendingDrawState', '554889e54157',
     'Static inference from stock code. Consumes pending ids/recipe/streams: ctx +121D0 vertex recipe, +121E0 state override record, +121E8..+121FC viewport, +12200..+1220C scissor, +12210 write mask, +12218 stencil ref, +1221C raster id, +1221E depth id, +12228 colour id, +122B0 stream records, +123C0 stream count. Source: target/handoff-menu-providers.md.'),
    (0x0135d4b0, 'InternRetailColorState', '554889e54157',
     'Static inference from stock code. Interns colour state into key table 0E389002 (id*0x44). Source: target/handoff-menu-providers.md.'),
    (0x02f34470, 'InternRetailDepthStencilState', '554889e54157',
     'Static inference from stock code. Interns depth-stencil state into table 0E385E9A (id*0x18). Source: target/handoff-menu-providers.md.'),
    (0x02f35760, 'InternRetailRasterState', '554889e54157',
     'Static inference from stock code. Interns raster state into table 0E384CFC (id*0x10, element size inferred). Source: target/handoff-menu-providers.md.'),
    (0x000fc310, 'ReserveRetailTransientVertexStream', '554889e54157',
     'Static inference from stock code. Reserves transient vertex stream space; stream record +8 records, +18 base. Source: target/handoff-menu-providers.md.'),
    (0x03866610, 'ConstructRetailScaleformTextureManagerAndSamplerBank', '554889e54157',
     'Static inference from stock code. Sets vptr 0A3E59A8 (0386664B/68), six sampler slots (nearest 038667D4/0386686A/03866900, linear 0386681F/038668B5/03866946), calls 0394CFE0. Source: target/handoff-sf-publish.md.'),
    (0x0394d3f0, 'PackRetailSamplerKey', '554889e54156',
     'Static inference from stock code. Packs the engine sampler key; axes tables 09E8CFA0/09E8CFF0/09E8CFC8. Source: target/handoff-sf-publish.md.'),
    (0x01a22184, 'StageRetailScaleformSolidRGBA', 'e877d4ffff4c',
     'Static inference from stock code. Capture point for solid fill RGBA at [RCX] (RBP-70) before 01A1F600 constant staging. Source: target/handoff-sf-publish.md.'),
    (0x01a2127b, 'ScaleformDrawContinuationAfterIndexedDraw', '4d8bbe182101',
     'Static inference from stock code. Original rollover context replay (mov r15,[r14+12118]); native publication does not substitute the command word. Source: target/handoff-sf-publish.md.'),
    (0x033126c0, 'CreateCRendererKeyStructuredBuffer', '554889e54883',
     'Static inference from stock code. Creates the key structured buffer published at 0BF0FEE8. Source: target/handoff-crenderer-init.md.'),
    (0x014cc350, 'CreateRetailPmtRecordStructuredBuffers', '554889e54157',
     'Static inference from stock code. pmt record buffers; children of 014C9990 may have GPU consumers (reader-side). Source: target/handoff-crenderer-init.md.'),
    (0x06f6c49b, 'RecordCRendererKeyBufferTransfer', 'e860e42ff9c6',
     'Static inference from stock code. Transfer record for the CRenderer key buffer. Source: target/handoff-crenderer-init.md.'),
    (0x064d2a90, 'RunCRendererInitModes8And20', '554889e54157',
     'Static inference from stock code. CRenderer init (modes 8/0x20); an existing ModeTwo name covers the mode-2 body only. Alias role. Source: target/handoff-crenderer-init.md.'),
    (0x03745721, 'TerrainCopyAtlasBlocksToBCPage', 'e8da51b2fcc5',
     'Static inference from stock code. Atlas to BC page move via 0026A900(ctx,dst,src); source [shell+18+8*mode] atlas +20, destination BA08. Source: target/handoff-row181-terrain4.md.'),
    (0x0643e2e2, 'TerrainLegacyFiveWayIndexMode', '488b051fd7f2',
     'Static inference from stock code. Native cut clears F578 only and rejoins 0643E383; not a five-way bindless consumer lowering. Source: target/handoff-row181-terrain4.md.'),
    (0x0354a54d, 'TerrainBindPageTableSemantic', '488b0d0c15e2',
     'Static inference from stock code. Terrain page-table semantic bind. Source: target/handoff-row181-terrain4.md.'),
    (0x0354a94c, 'TerrainBindLookupSemantic', '488b0df510e2',
     'Static inference from stock code. Terrain lookup semantic bind. Source: target/handoff-row181-terrain4.md.'),
    (0x0134ef90, 'RenderBillboardBatchesFrameJob', '554889e54157',
     'Static inference from stock code. Inference of role. Empty draws handled; count!=0 traps by design. Source: target/handoff-billboard-readers.md.'),
    (0x0134f931, 'BindBillboardTechniquePass', '488b057015bd',
     'Static inference from stock code. No installer patches it. Source: target/handoff-billboard-readers.md.'),
    (0x02d75b5e, 'AmbientGridArm', '0fb73571fa33',
     'Static inference from stock code. Ambient compute arm detour (E9 to native). Source: target/handoff-ambient-compute.md.'),
    (0x02d75ecb, 'AmbientGridArmJoin', '803d2ff7330a',
     'Static inference from stock code. Join after the ambient arm. Source: target/handoff-ambient-compute.md.'),
    (0x01bc4e90, 'AmbientTypedGridRootsCreate', '554889e54157',
     'Static inference from stock code. Creates ambient typed grid roots (D0B5510/18/20). Source: target/handoff-ambient-compute.md.'),
    (0x03184bfe, 'UploadAmbientUniform120', 'e8fd5c0efd80',
     'Static inference from stock code. Upload of the 120-byte ambient uniform; live A8 publish pending. Source: target/handoff-ambient-classify.md.'),
    (0x01a1e560, 'RunSchedulerFrameCleanupWrapper', '488b0591f456',
     'Static inference from stock code. Tests [AF8D9F8]+5C&1 then calls 01A1E5E0 for AF8D9F0 and AF8D9F8 (01A1E581/01A1E58D); null AF8D9F0 behind live AF8D9F8 faults at 0x5C in stock. Source: target/handoff-frame-cleanup.md.'),
)

WAVE2_DATA = (
    (0x0e7bbbb4, 0x0113ca51, '408a355cf1670d', 3,
     'g_retailHdrOutputEnable', 'Renderer HDR output enable byte; stores at 03F712DC (app policy) and 0851C7D2 (console device init); read by the ordered UI gate 018E4750 and 02F5F3ED. Retained SDR config keeps it 0. Source: target/handoff-ui-hdr.md.'),
    (0x0e7bbaac, 0x0113cac5, '8a0de1ef670d', 2,
     'g_retailSecondaryOutputEnableSnapshot', 'Early secondary-enable snapshot read at 018E4600/018E4750. Role from reads only (inference). Source: target/handoff-ui-hdr.md.'),
    (0x0bf1a4f0, 0x04236b83, '488b356639ce07', 3,
     'g_sceneTransientHalfPairRoot0', 'Half-resolution RGBA16F transient root cell stored at 04236C35 (survey stop 1 identity: root cell, not registry ID). Source: target/handoff-survey-stop1.md.'),
    (0x0bf1a4f8, 0x04236c2a, '488b35c738ce07', 3,
     'g_sceneTransientHalfPairRoot1', 'Second half-pair root cell stored at 04236C74. Source: target/handoff-survey-stop1.md.'),
    (0x0e3cf370, 0x0006eb98, '488b05d107360e', 3,
     'g_quadListIndexObject', 'Quad-list index object read by the reader draws (+124C8 index object). Source: target/handoff-reader-draws.md.'),
    (0x0e7bb868, 0x02f5f735, '4c8b352cc1850b', 3,
     'g_imEffect', 'Retail im effect pointer used by menu providers. Source: target/handoff-menu-providers.md.'),
    (0x0e7bb870, 0x02f5f756, '488d0d13c1850b', 3,
     'g_imTechniqueSelector', 'im technique selector used by menu providers. Source: target/handoff-menu-providers.md.'),
    (0x0bf0fee8, 0x0092c592, '488b154f395e0b', 3,
     'CRendererKeyStructuredBuffer', 'Published key structured buffer cell; only 064DB8D9 clears it (CRenderer shutdown). Source: target/handoff-crenderer-init.md.'),
)

# data rows: (zero-fill ELF VA, RIP reference VA, reference instruction bytes, disp32 offset, role, note)

_CODE_ROWS = {ea: (role, bytes.fromhex(raw), note) for ea, role, raw, note in WAVE2_CODE}
_DATA_ROWS = {
    ea: (ref, bytes.fromhex(raw), disp, role, note)
    for ea, ref, raw, disp, role, note in WAVE2_DATA
}
if len(_CODE_ROWS) != len(WAVE2_CODE) or len(_DATA_ROWS) != len(WAVE2_DATA):
    raise ValueError('Duplicate wave 2 row')
if set(_CODE_ROWS) & set(_DATA_ROWS):
    raise ValueError('Wave 2 code and data rows overlap')
if len(_CODE_ROWS) + len(_DATA_ROWS) > 80:
    raise ValueError('Wave 2 is capped at 80 addresses')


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
            if not ida_segment.getseg(ea) or not any(
                    va + size <= ea < va + mem for _, _, _, va, _, size, mem, _ in loads):
                raise ValueError(f'Missing zero-fill ELF VA mapping at {ea:#x}')
            if ida_loader.get_fileregion_offset(ea) != -1:
                raise ValueError(f'Unexpected IDA file backing for zero-fill at {ea:#x}')
            if reference + len(original) + struct.unpack_from('<i', original, disp)[0] != ea:
                raise ValueError(f'Unexpected RIP-relative data address at {reference:#x}')
            mapping[ea] = {'zero_fill': True, 'reference': f'{reference:#x}', **ref_map}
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
    for ea, name in planned_names.items():
        if not ida_name.set_name(ea, name, ida_name.SN_NOWARN):
            raise ValueError(f'Unable to name {ea:#x} as {name}')
    for ea, comment in planned_comments.items():
        if not ida_bytes.set_cmt(ea, comment, True):
            raise ValueError(f'Unable to annotate {ea:#x}')
    for ea in annotations:
        head = tails.get(ea, ea)
        rows[f'{ea:#x}']['head'] = f'{head:#x}'
        rows[f'{ea:#x}']['name'] = ida_name.get_name(head)
        rows[f'{ea:#x}']['repeatable_comment'] = ida_bytes.get_cmt(head, True)
    snapshot = {'database': database.as_posix(), 'elf_sha256': EXPECTED_SHA256, 'rows': rows}
    if verify:
        if snapshot != prior['snapshot']:
            mismatches = [ea for ea in rows if rows[ea] != prior['snapshot']['rows'].get(ea)]
            raise ValueError(f'Reopened snapshot differs from apply snapshot: {mismatches}')
        receipt.with_suffix('.verified.json').write_text(json.dumps({
            'snapshot': snapshot, 'db_sha256': db_before}, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 2 verified exact reopened names, repeatable comments and ELF mappings for {len(rows)} addresses')
    else:
        if not ida_loader.save_database(str(database), 0):
            raise RuntimeError(f'Unable to save {database}')
        receipt.write_text(json.dumps({
            'db_sha256_before': db_before,
            'db_sha256_after': sha256_file(database),
            'snapshot': snapshot,
            'named': {f'{ea:#x}': role for ea, role in planned_names.items()},
            'preserved_names_kept': preserved,
            'conflicts': conflicts,
            'comment_heads_updated': len(planned_comments),
        }, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 2 applied and saved {len(rows)} addresses ({len(planned_names)} newly named, {len(conflicts)} conflicts listed)')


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
