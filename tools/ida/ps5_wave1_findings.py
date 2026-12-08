"""Byte-guarded ELF-VA findings: wave 1, hair and row 180.

Headless arguments: apply|verify <exact-db.i64> <apply-receipt.json>.
"""

_CODE = (
    (0x040B98F0, 'BuildHairExtentResourceBank', '554889e5415741564155', 'Observed entry at 0647E376 in smh-pe.log; static analysis also finds a distinct mode-0 caller. Stock boot stopped before both tails completed. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9925, 'PublishHairExtentBankMode', '88477c', 'Static inference from stock code. Stores outgoing mode byte at shell+7C before the constructors. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0647E4A0, 'ReleaseHairExtentResourceBank', '554889e54156534c8b77', 'Static inference from stock code. Tests slots, releases aliases before their roots and clears stock cells; CPU release does not establish GPU last use. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0647E7C0, 'RecreateHairResourceTails', '554889e5415741564154', 'Static inference from stock code. Separate recreation callback; staged entry fence remains; not witnessed. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0647E963, 'CallRecreateHairExtentResourceBank', 'e888afc3fd', 'Static inference from stock code. Recreate A call with a real continuation; behind the entry fence. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0647E987, 'TailRecreateHairKeyBanksAndGlobalBuffers', 'e954ac7002', 'Static inference from stock code. Restored-frame JMP to B; returns to the outer caller (0852FD9E on this registered path), not to 0647E98C. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0647E383, 'ContinueAfterHairGlobalBufferTail', '498b0424', 'Static inference from stock code. Ordinary B call return to canary check; not witnessed in the title. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B998D, 'CallBuildHairPrimaryExtentTarget', 'e8fe0c7bff', 'Static inference from stock code. +00 keyed W x H target, engine format 11, transient key 002C0020. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B99E6, 'CallBuildHairPrimaryExtentTextureAlias', 'e895fdb0fd', 'Static inference from stock code. +08 same backing as +00; deferred while backing remains unmaterialized. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9A21, 'CallBuildHairExtentTiledBuffer', 'e8ea217bff', 'Static inference from stock code. +10 keyed transient raw root; count derives from W and H. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9A4B, 'CallBuildHairExtentTiledRawAlias', 'e8f0402afd', 'Static inference from stock code. +18 full-range transient alias; static path can queue a deferred view. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9A7A, 'CallBuildHairExtent64ElementBuffer', 'e851be51fe', 'Static inference from stock code. +20 immediate 64 x 4-byte root; null source does not prove initialized bytes. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9B12, 'CallBuildHairTileExtentStorageImage', 'e8790b7bff', 'Static inference from stock code. +30 R8 ceil(W/16) x ceil(H/16) root, stock flags A8; separate from +40. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9B6A, 'CallBuildHairTileExtentTextureAlias', 'e811fcb0fd', 'Static inference from stock code. +38 same backing alias of +30, not the independent +40 target. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9BA6, 'CallBuildHairTileExtentIndependentTarget', 'e8e50a7bff', 'Static inference from stock code. +40 separate small R8 root with flags 28, not the +38 alias. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9BD7, 'CallBuildHairTileExtentTransientBuffer', 'e834207bff', 'Static inference from stock code. +48 count is tile-width times tile-height, 4 byte stride; keyed transient root. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9C02, 'CallBuildHairTileExtentTransientRawAlias', 'e8393f2afd', 'Static inference from stock code. +50 full-range alias of +48; not an observed shader use. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9C33, 'CallBuildHairExtent8ElementBuffer', 'e898bc51fe', 'Static inference from stock code. +58 immediate 8 x 4-byte root. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x040B9C52, 'CallBuildHairExtent8ElementRawAlias', 'e8e93e2afd', 'Static inference from stock code. +60 second immediate raw alias candidate using shared pool; not reached in boot. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x08B895E0, 'BuildHairKeyBanksAndGlobalBuffers', '554889e5415741564155', 'Static inference from stock code. Three key banks then both global buffer/view pairs on all size-selector arms; not witnessed. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x08B89370, 'BuildHairKeyBank', '554889e5415741564155', 'Static inference from stock code. Two separately backed roots before TLS check. Later history-transfer ledger corrects stock owner+60 to 0x100, not 4. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0628AA0A, 'ReadHairExtentBankCpuDimensions', '488b5008', 'Static inference from stock code. Static +00 backing extent/mip reader; fixture native path preserves the stock math at 0628AA1A. No runtime consumer witness. Source: target/handoff-hairA2.md.'),
    (0x011EA1A8, 'ReadHairTileExtentRenderAttachment', '4d8b6630', 'Static inference from stock code. Owner-qualified fixture records +30 attachment receipt, then stock zero-console-target route. No actual GPU bind or clear proven. Source: target/handoff-hairA2.md.'),
    (0x064DEDD5, 'CallRetireHairExtentResourceBank', 'e8c6f6f9ff', 'Static inference from stock code. Fixture retires native generation then calls stock 0647E4A0 and returns to 064DEDDA; title shutdown not witnessed. Source: target/handoff-hairA2.md.'),
    (0x011E986C, 'BeginNonemptyHairExtentRecording', 'be4f000000', 'Static inference from stock code. Stock body after mask predicates; handoff guards native bank accesses, not a lowering. Source: target/handoff-hairA2.md.'),
    (0x06453E52, 'ReadHairExtentAliasForStateEnumeration', '488b0597c1aa05', 'Static inference from stock code. Owner-qualified +08 read; static dominance only. Handoff fixture guard does not lower state. Source: target/handoff-hairA2.md.'),
    (0x029C3E23, 'ReadHairExtentAliasForModeFiveEnumeration', '488b05c6c15309', 'Static inference from stock code. Owner-qualified +08 read; static dominance only, no title invocation observed. Source: target/handoff-hairA2.md.'),
    (0x0643B92C, 'ReadHairTileExtentBackingForState', '488b05e546ac05', 'Static inference from stock code. +30 selection depends on mask/fallback; guards dependent 0643B983, not evidence that a command was sent. Source: target/handoff-hairA2.md.'),
    (0x0643BB28, 'ReadHairTileExtentBackingForBinding', '488b0de944ac05', 'Static inference from stock code. Static +30 read with fallback path; fixture guard is not a GPU binding implementation. Source: target/handoff-hairA2.md.'),
    (0x0384622B, 'CallUseHairExtentBankForTemporalReconstruction', 'e8d04cc302', 'Static inference from stock code. Static edge to 0647AF00 after nonempty predicates; fixture trap is not implementation. Source: target/handoff-hairA2.md.'),
    (0x0135DC79, 'CallAllocateImmediateRawViewDescriptor', 'e8d2040000', 'Observed stack ancestry from second hair raw alias; shared raw-view path, not hair-exclusive. Source: target/hairA-consumers.md.'),
    (0x0135E183, 'CheckRawViewDescriptorPoolCapacity', '3b050b0b060d', 'Static inference from stock code. Static freelist head/capacity comparison before INT41. Head and capacity both zero is inferred, not printed by live log. Source: target/hairA-consumers.md.'),
    (0x011E9F91, 'TailAttachHairTileExtentOnEmptyFrame', '488d3d5060d10a', 'Static inference from stock code. Reject arm tail JMP to 011EA170; +30 null tolerated; no actual bind witnessed. Source: target/hairA-consumers.md.'),
    (0x030F5C43, 'BeginHairExtentAliasDispatchArm', '803d97d6e00801', 'Static inference from stock code. Static gated +08 read, then +00 dims for rounded-up 8x8 dispatch; not observed. Source: target/hairA-consumers.md.'),
    (0x01BCAE42, 'CheckNormalizedTextureViewPoolCapacity', '3b0dfc3d7f0c', 'Static inference from stock code. Static other pool (0E3BEC30), distinct from immediate raw-view pool; cold deferred arm avoids it. Source: target/hairA-consumers.md.'),
    (0x08B8969B, 'CallBuildHairGlobalFourByteRoot', 'e830c2a4f9', 'Static inference from stock code. Index 0 stride 4, tag 27; fixture and stock checks do not prove GPU use. Source: target/handoff-hairB1.md.'),
    (0x08B896CD, 'CallBuildHairGlobalFourByteAlias', 'e86e447df8', 'Static inference from stock code. Full-range alias of index 0, not independent backing. Original null-root assertion retained on failure. Source: target/handoff-hairB1.md.'),
    (0x08B896FE, 'CallBuildHairGlobal36ByteRoot', 'e8cdc1a4f9', 'Static inference from stock code. Selector-derived index 1 count and stride 0x24; native admission requires index 0 in same generation. Source: target/handoff-hairB1.md.'),
    (0x08B89723, 'CallBuildHairGlobal36ByteAlias', 'e818447df8', 'Static inference from stock code. Full-range alias of index 1. No title boot evidence. Source: target/handoff-hairB1.md.'),
    (0x08B89644, 'LoadHairGlobalBufferSizeSelector', '8b83c8000000', 'Static inference from stock code. Reads u32 at config+0xC8; not proof of actual selected capacity. Source: target/handoff-hairB1.md.'),
    (0x064DECB9, 'ReleaseHairGlobalFourByteAlias', '4c8b3588791908', 'Static inference from stock code. Stock alias release precedes root release; fixture checks order, not actual GPU retirement. Source: target/handoff-hairB1.md.'),
    (0x064DED23, 'ReleaseHairGlobal36ByteAlias', '4c8b350e791908', 'Static inference from stock code. Stock alias release precedes root release; no live teardown witness. Source: target/handoff-hairB1.md.'),
    (0x064DED76, 'ReleaseHairGlobalFourByteRoot', '488b3dc3781908', 'Static inference from stock code. Destruction follows alias handling; no stock GPU last-use evidence here. Source: target/handoff-hairB1.md.'),
    (0x064DED82, 'ReleaseHairGlobal36ByteRoot', '488b3da7781908', 'Static inference from stock code. Stock second root destroy, before four-slot clear. Source: target/handoff-hairB1.md.'),
    (0x06288250, 'CloseHairKeyMapsAndReadGlobalGeometry', '554889e5415741564155', 'Static inference from stock code. Proposed callback role: closes three maps then reads global-buffer geometry; cold-frame cadence not witnessed. Source: target/handoff-hairB1b.md.'),
    (0x0628834A, 'LoadHairGlobalFourByteGeometry', '4c8b3defe23e08', 'Static inference from stock code. Register users are scalar count/stride in static def-use walk; fixture uses immutable shadow, not a guest root. Source: target/handoff-hairB1b.md.'),
    (0x062883DD, 'LoadHairGlobal36ByteGeometry', '488b054ce23e08', 'Static inference from stock code. CPU count read; cold reachability inferred from both callback arms rejoining. Source: target/handoff-hairB1b.md.'),
    (0x06288FA9, 'LoadHairGlobalGeometryForHalfRange', '488b0590d63e08', 'Static inference from stock code. Count times stride shifted right one toward 0E676678; not a submit. Source: target/handoff-hairB1b.md.'),
    (0x06289654, 'LoadHairGlobalGeometryForCapacity', '4c8b3de5cf3e08', 'Static inference from stock code. Scalar capacity calculation; no retail hit witnessed. Source: target/handoff-hairB1b.md.'),
    (0x06405A0D, 'ReadHairGlobalInlineViewForState', '488b052c0c2708', 'Static inference from stock code. Static mode 1/flag 1 enumerator; fixture records request but no native barrier drains it. Source: target/handoff-hairB1b.md.'),
    (0x02AB54A3, 'LoadHairGlobalRootForAttachmentState', '488b159611bc0b', 'Static inference from stock code. Shared null-tolerant bookkeeping path includes mode-0 caller; native fixture records request then follows stock null branch. Source: target/handoff-hairB1b.md.'),
    (0x029C3CFD, 'ReadHairGlobalFourByteRootForModeFive', '488b353c29cb0b', 'Static inference from stock code. Static callback mode 5, gated; fixture state request is not a Vulkan barrier. Source: target/handoff-hairB1b.md.'),
    (0x029C3D41, 'ReadHairGlobal36ByteRootForModeFive', '488b35e828cb0b', 'Static inference from stock code. Second root on same enumerator; no live callback observed. Source: target/handoff-hairB1b.md.'),
    (0x06453D32, 'ReadHairGlobalFourByteRootForModeOne', '488b3507292208', 'Static inference from stock code. Static callback mode 1; preserves callback identity in fixture, no live use proven. Source: target/handoff-hairB1b.md.'),
    (0x06453D76, 'ReadHairGlobal36ByteRootForModeOne', '488b35b3282208', 'Static inference from stock code. Second root/mode 1 callback; no live use proven. Source: target/handoff-hairB1b.md.'),
    (0x08B893FD, 'CallCreateHairKeyRenderDestination', 'e8ce2804f9', 'Static inference from stock code. First factory cut publishes render-facing root; fixture does not establish live resource use. Source: target/handoff-hairB2.md.'),
    (0x08B89432, 'CallCreateHairKeyCpuTransferSource', 'e8992804f9', 'Static inference from stock code. Second factory cut publishes separately backed CPU-write source; no native title transfer attached. Source: target/handoff-hairB2.md.'),
    (0x08B897F0, 'ReserveHairKeyBankSlot', '554889e5415741564155', 'Static inference from stock code. Static atomic key reservation and occupancy; lease close relies on title writer quiescence. Source: target/handoff-hairB2.md.'),
    (0x0133D230, 'MapHairKeyBankWriteSource', '554889e5415741564155', 'Static inference from stock code. Role qualified to three owner calls; stock mapper also has other callers. Publishes address last after pitch/slice/extent on fixture path. Source: target/handoff-hairB2.md.'),
    (0x0626E7E1, 'MapHairKeyBank128', 'e84aea0cfb', 'Static inference from stock code. Owner-qualified open of the cached second root, conditional on null map; not witnessed. Source: target/handoff-hairB2.md.'),
    (0x0626E8AC, 'MapHairKeyBank150', 'e87fe90cfb', 'Static inference from stock code. Owner-qualified open of the cached second root, conditional on null map; not witnessed. Source: target/handoff-hairB2.md.'),
    (0x0626E977, 'MapHairKeyBank320', 'e8b4e80cfb', 'Static inference from stock code. Owner-qualified open of the cached second root, conditional on null map; not witnessed. Source: target/handoff-hairB2.md.'),
    (0x06288274, 'ClearHairKeyBankCpuMaps', '4889051de23e08', 'Static inference from stock code. First of three stock pointer clears; does not flush cache or prove writer or GPU completion. Source: target/handoff-hairB2.md.'),
    (0x06F6A04E, 'RecordHairKeyBank128Transfer', 'e80d0630f9', 'Static inference from stock code. Owner-specific call; fixture traps native ownership, no actual title transfer. Source: target/handoff-hairB2.md.'),
    (0x06F6A05D, 'RecordHairKeyBank150Transfer', 'e8fe0530f9', 'Static inference from stock code. Owner-specific call; fixture traps native ownership, no actual title transfer. Source: target/handoff-hairB2.md.'),
    (0x06F6A06C, 'RecordHairKeyBank320Transfer', 'e8ef0530f9', 'Static inference from stock code. Owner-specific call; fixture traps native ownership, no actual title transfer. Source: target/handoff-hairB2.md.'),
    (0x0026A660, 'RecordHairKeyBankUpload', '554889e5415741564154', 'Static inference from stock code. Caller-qualified role only: whole-subresource destination is first recipe, source second; static shader/descriptors corroborate direction, not execution. Source: docs/history/ps5-row180-hair-history-transfer.md.'),
    (0x08B89794, 'InvalidateHairHistoryStamps', '890d7ecfae05', 'Static inference from stock code. First store of frame minus 255 in three slots after TLS gate. CPU history, not a fence or generation. Source: docs/history/ps5-row180-hair-history-transfer.md.'),
    (0x06F684C0, 'RunHairKeyBankTransferCallback', '554889e5415741564155', 'Static inference from stock code. Independently queued; static CFG reaches all three helper calls even with no occupancy guard. Cold execution not observed. Source: docs/history/ps5-row180-hair-history-transfer.md.'),
    (0x0026BE6D, 'DispatchHairKeySubresourceCopy', 'e8bed0cf08', 'Static inference from stock code. Static selected-program edge conditional on control bit 0; stock arguments 64,height,1 are not proven native group geometry. Source: docs/history/ps5-row180-hair-history-transfer.md.'),
    (0x0386EE38, 'InitializeOptionalMirrorOrSubsurfaceGeometry', 'e803f94002', 'Static inference from stock code. Shared row-180/181 cut; row-180 admission and mirror ancestry are distinct. Staged mirror remains UD2; not a live row-181 witness. Source: target/row181-182-next-cuts.md.'),
)

_DATA = (
    (0x0BEFFFE8, 0x0647E350, '488d3d911ca805', 3, 'g_hairExtentResourceBank', 'Static inference from stock code. Mode-1 static shell, not mode-zero wrapper; native design leaves guest slots null. Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0E676418, 0x08B895FB, '488d3d16ceae05', 3, 'g_hairKeyBank150', 'Static inference from stock code. First root pair in B initialization order, 64 x 150, engine 1D (sRGB). Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0E676480, 0x08B89618, '488d3d61ceae05', 3, 'g_hairKeyBank128', 'Static inference from stock code. Second root pair in B initialization order, 64 x 128, engine 1C (UNORM). Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0E6764E8, 0x08B8962E, '488d3db3ceae05', 3, 'g_hairKeyBank320', 'Static inference from stock code. Third root pair in B initialization order, 64 x 320, engine 29 (R32 float). Source: docs/history/ps5-row180-hair-resource-tails.md.'),
    (0x0E676640, 0x08B896A4, '48890595cfae05', 3, 'g_hairGlobalFourByteRoot', 'Static inference from stock code. Index 0 stock root cell (stride 4). Source: target/handoff-hairB1.md.'),
    (0x0E676648, 0x08B896D2, '4889056fcfae05', 3, 'g_hairGlobalFourByteAlias', 'Static inference from stock code. Index 0 stock full-range raw alias cell. Source: target/handoff-hairB1.md.'),
    (0x0E676630, 0x08B89707, '48890522cfae05', 3, 'g_hairGlobal36ByteRoot', 'Static inference from stock code. Index 1 stock root cell (stride 0x24). Source: target/handoff-hairB1.md.'),
    (0x0E676638, 0x08B89728, '48890509cfae05', 3, 'g_hairGlobal36ByteAlias', 'Static inference from stock code. Index 1 stock full-range raw alias cell. Source: target/handoff-hairB1.md.'),
    (0x0E3BDE30, 0x0026B794, '488d159526150e', 3, 'g_copySubresourceTexturePrograms', 'Static inference from stock code. Static 125-entry program table; selected ordinals 120 and 123, not observed dispatch. Source: docs/history/ps5-row180-hair-history-transfer.md.'),
)

WAVE1_FINDINGS = {ea: (name, bytes.fromhex(raw), note) for ea, name, raw, note in _CODE}
WAVE1_DATA_FINDINGS = {
    ea: (ref, bytes.fromhex(raw), disp, name, note)
    for ea, ref, raw, disp, name, note in _DATA
}
EXPECTED_SHA256 = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'


def run(mode, expected_db, receipt):
    """Apply or verify only this batch; receipt compares exact persisted state."""
    import hashlib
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
    ida_auto.auto_wait()
    if ida_nalt.retrieve_input_file_sha256().hex() != EXPECTED_SHA256:
        raise ValueError('Unexpected IDA input ELF digest')
    elf_path = Path(__file__).resolve().parents[2] / '_decomp/ps5-retail/eboot.elf'
    receipt = Path(receipt)
    annotations = {ea: (role, note) for ea, (role, _, note) in WAVE1_FINDINGS.items()}
    mapping = {}
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        if hashlib.sha256(elf).hexdigest() != EXPECTED_SHA256:
            raise ValueError('Unexpected disk ELF digest')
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

        for ea, (_, original, _) in WAVE1_FINDINGS.items():
            mapping[ea] = check_original(ea, original)
        for ea, (reference, original, disp, role, note) in WAVE1_DATA_FINDINGS.items():
            ref_map = check_original(reference, original)
            segment = ida_segment.getseg(ea)
            if not segment or not any(va + size <= ea < va + mem for _, _, _, va, _, size, mem, _ in loads):
                raise ValueError(f'Missing zero-fill ELF VA mapping at {ea:#x}')
            if ida_loader.get_fileregion_offset(ea) != -1:
                raise ValueError(f'Unexpected IDA file backing for zero-fill at {ea:#x}')
            if reference + len(original) + struct.unpack_from('<i', original, disp)[0] != ea:
                raise ValueError(f'Unexpected RIP-relative data address at {reference:#x}')
            mapping[ea] = {'zero_fill': True, 'reference': f'{reference:#x}', **ref_map}
            annotations[ea] = (role, note)

    planned_names = {}
    expected_lines = {}
    rows = {}
    for ea, (role, note) in sorted(annotations.items()):
        flags = ida_bytes.get_flags(ea)
        head = ea
        current = ida_name.get_name(ea)
        line = f'{role}. {note}'
        if ida_bytes.is_tail(flags):
            head = ida_bytes.get_item_head(ea)
            if ea not in WAVE1_DATA_FINDINGS or not ida_bytes.is_data(ida_bytes.get_flags(head)):
                raise ValueError(f'Unexpected item tail at {ea:#x} in item {head:#x}')
            line = f'+{ea-head:#x} ({ea:#x}): {line}'
        elif not current or ida_bytes.has_dummy_name(flags):
            if verify:
                raise ValueError(f'Missing meaningful name at {ea:#x}')
            owner = ida_name.get_name_ea(ida_idaapi.BADADDR, role)
            if owner not in (ida_idaapi.BADADDR, ea) or role in planned_names.values():
                raise ValueError(f'Name collision for {role} at {ea:#x}: {owner:#x}')
            planned_names[ea] = role
        expected_lines.setdefault(head, []).append(line)
        rows[f'{ea:#x}'] = {'head': f'{head:#x}', 'role': role, 'evidence_line': line, **mapping[ea]}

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
    for row in rows.values():
        head = int(row['head'], 16)
        row['name'] = ida_name.get_name(head)
        row['repeatable_comment'] = ida_bytes.get_cmt(head, True)
    snapshot = {'database': database.as_posix(), 'elf_sha256': EXPECTED_SHA256, 'rows': rows}
    if verify:
        expected = json.loads(receipt.read_text(encoding='utf-8'))
        if snapshot != expected['snapshot']:
            mismatches = [ea for ea in rows if rows[ea] != expected['snapshot']['rows'].get(ea)]
            raise ValueError(f'Reopened snapshot differs from apply snapshot: {mismatches}')
        receipt.with_suffix('.verified.json').write_text(
            json.dumps(snapshot, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 1 verified exact reopened names, repeatable comments and ELF mappings for {len(rows)} addresses')
    else:
        if not ida_loader.save_database(str(database), 0):
            raise RuntimeError(f'Unable to save {database}')
        receipt.write_text(json.dumps({
            'snapshot': snapshot,
            'named': [f'{ea:#x}' for ea in planned_names],
            'comment_heads_updated': len(planned_comments),
        }, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 1 applied and saved {len(rows)} addresses ({len(planned_names)} newly named)')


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
