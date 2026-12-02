"""Byte-guarded ELF-VA findings: wave 1b (queued names and comments, slice 2).

Headless arguments: apply|verify <exact-db.i64> <receipt.json>.
Rows come from target/handoff-*.md and target/census/shard-*.md queues.
Policy: a dummy or absent name is set; an existing meaningful name is preserved
and the role is recorded as a repeatable-comment alias.
"""

WAVE1B_ROWS = (
    (0x0386a690, 'CreateKeyedRenderTargetAndView', '554889e54157', 'code', 'key=(last<<16)|first; key 0 = standalone 01BC7E10 arm. Source: target/handoff-prim-keyedtarget.md.'),
    (0x0386a650, 'CreateKeyedDepthTargetFlags48', '554889e50fb6', 'code', 'Sets flags=extra|0x48|((desc[13]&0x10)<<3), then calls 0386A690. Source: target/handoff-prim-keyedtarget.md.'),
    (0x0386a67b, None, '4883c4205dc3', 'code', '0386A650 -> 0386A690 inner call; outer caller [rbp+8]. Source: target/handoff-prim-keyedtarget.md.'),
    (0x0386bc10, 'CreateKeyedTransientBuffer', '554889e54157', 'code', 'key==0 -> 025D58D0 primitive; key!=0 heap backing with tag-2 planner node. Source: target/handoff-prim-keyedtarget.md.'),
    (0x040d4180, 'InitTransientTextureBackingNode', '554889e54157', 'code', 'Keyed arm: queues view in 0E3D1F08 and descriptor request in 0E3D1F18; no console memory produced. Source: target/handoff-prim-keyedtarget.md.'),
    (0x08516fe0, 'BuildTransientColorTargetWrapper', '554889e54157', 'code', 'Color wrapper for keyed transient targets. Source: target/handoff-prim-keyedtarget.md.'),
    (0x085177b0, 'BuildTransientDepthTargetWrapper', '554889e54157', 'code', 'Depth wrapper (flags&0x40). Source: target/handoff-prim-keyedtarget.md.'),
    (0x01bcb3a0, 'AllocateRendererResourceRegistryEntry', '554889e54157', 'code', 'Freelist 0E3B51E0/E8 ID; RendererResourceRegistry. Source: target/handoff-prim-keyedtarget.md.'),
    (0x01bcbc30, 'ReleaseRendererResourceRegistryEntry', '554889e55350', 'code', 'Source: target/handoff-prim-keyedtarget.md.'),
    (0x08517230, 'PackTargetViewSubresourceRange', '448b060fb647', 'code', 'Source: target/handoff-prim-keyedtarget.md.'),
    (0x018e4600, 'DrawOrderedUiRecordBanks', '554889e54157', 'code', 'Source: target/handoff-prim-menugaps.md (proposed canonical queue).'),
    (0x051e23c0, 'OrderedRecordSlot30Wrapper', '554889e54157', 'code', 'Calls 018E48C0 at 051E23FC. Source: target/handoff-prim-menugaps.md.'),
    (0x01a1ab30, 'QueueScaleformTextureShell', '554889e54157', 'code', 'Source: target/handoff-prim-menugaps.md.'),
    (0x01a1bfc0, 'ScaleformTextureManagerCreateTexture', '554889e54157', 'code', 'Calls 01A1ABCF then 01BCBCD0; rcx not recovered statically. Source: target/handoff-prim-menugaps.md, target/handoff-prim-texfamily.md.'),
    (0x021d14a0, 'DrainRetailStreamingCompletions', '554889e54157', 'code', 'Source: target/handoff-prim-menugaps.md.'),
    (0x06f25920, 'SynchronousStreamingSlotDrain', '554889e55350', 'code', 'Source: target/handoff-prim-menugaps.md.'),
    (0x0226d8b0, 'ResolveStreamingTextureSlotById', '554889e54157', 'code', '(id, sync). Source: target/handoff-prim-menugaps.md.'),
    (0x0524a2d0, 'BuildScaleformMovieRequest', '554889e54157', 'code', 'Source: target/handoff-prim-menugaps.md.'),
    (0x02996140, 'InitializeTerrainGeometryResources', '554889e54157', 'code', 'Existing alias; preserved if already named. Source: target/handoff-prim-menugaps.md.'),
    (0x02996272, 'CreateTerrainGeometryRoot', 'e89959ed0048', 'code', 'Call site, 4 MiB root. Source: target/handoff-prim-menugaps.md.'),
    (0x029962a4, 'CreateTerrainGeometryRawAlias', 'e897789cfe48', 'code', 'Call site, alias of root. Source: target/handoff-prim-menugaps.md.'),
    (0x0852fe10, 'DrainTransientRendererSlots', '554889e54157', 'code', 'Source: target/handoff-prim-viewlists.md.'),
    (0x0852fe83, 'SkipEmptyStockPhysicalSlot', '0f844c0d0000', 'code', 'Source: target/handoff-prim-viewlists.md.'),
    (0x08530bea, 'PublishTransientRendererReady', 'c6056735e505', 'code', 'Source: target/handoff-prim-viewlists.md.'),
    (0x0852fabe, 'CompareTransientSlotCountBeforeReset', '48833d6224ea', 'code', 'Source: target/handoff-prim-viewlists.md.'),
    (0x01bc9700, 'ConstructDefaultAliasOfViewBacking', '554889e55348', 'code', 'Source: target/handoff-prim-textureview.md.'),
    (0x01bc992e, 'EnqueueTextureViewList10', '488b0ddb8580', 'code', 'Source: target/handoff-prim-textureview.md.'),
    (0x01bc9a61, 'UpdateTextureViewList10Recipe', '488b1da88480', 'code', 'Source: target/handoff-prim-textureview.md.'),
    (0x08521aa0, 'RemoveDeferredTextureViewAndFreeRecord', '554889e54157', 'code', 'Source: target/handoff-prim-textureview.md.'),
    (0x002f267e, 'RetireRetailTextureAuxiliaryViewFromDestructor', '4d8b75184d85', 'code', 'Retire at 002F272C. Source: target/handoff-prim-misc.md.'),
    (0x00001340, 'InitAgcToolkitProgramBank', '554889e54157', 'code', 'Source: target/handoff-prim-f68.md.'),
    (0x02e854f0, 'PublishRendererGpuScratchRingAndInstanceBlocks', '554889e54156', 'code', 'Source: target/handoff-rcb.md.'),
    (0x063f4480, 'RecordRendererAccelerationStructureBuilds', '554889e54157', 'code', 'Inference. Source: target/handoff-rcb.md.'),
    (0x03507b50, 'InitializeRetailBillboardBanks', '554889e54157', 'code', 'Candidate. Source: target/handoff-deftex.md.'),
    (0x03508fde, 'SeedBillboardRecordDefaultSampledLanes', '488b15134227', 'code', 'Source: target/handoff-deftex.md.'),
    (0x03509a7b, 'SeedBillboardColdSampledLanes', '488b05763727', 'code', 'Source: target/handoff-deftex.md.'),
    (0x061acf6b, 'ResolveBillboardLiveFallbackDescriptor', '488b3586025d', 'code', 'Source: target/handoff-deftex.md.'),
    (0x011f5faf, 'RefreshBillboardSelectedDescriptorLane', 'e84c4907ff4c', 'code', 'Source: target/handoff-deftex.md.'),
    (0x0699ec2b, 'RetireBillboardCpuRecordBank', '488b3d76c358', 'code', 'Source: target/handoff-deftex.md.'),
    (0x08f25b80, 'BuildRetailDepthOrStencilSampledPlane', 'c5f8100d68b9', 'code', 'Stencil selector and depth-class split at 08F25BF0..C3F. Source: target/handoff-prim-formats.md.'),
    (0x0699cb7e, 'RegisterRow181AppSettingsListener', 'ff90e0000000', 'code', 'Source: target/census/shard-row181.md (canonical annotation queue).'),
    (0x02bae2d0, 'InsertAndInvokeAppSettingsListener', '488d8fb82200', 'code', 'Source: target/census/shard-row181.md.'),
    (0x02bae341, 'DispatchPlainListenerSynchronously', 'ffe04889b2c0', 'code', 'Source: target/census/shard-row181.md.'),
    (0x0608f250, 'PublishWaterSettingsModeFlags', '8b8694060000', 'code', 'Water identity inferred; literal compare and flag stores verified. Source: target/census/shard-row181.md.'),
    (0x021badf0, 'InitializeStartupPoolAndKeyTables', '554889e54157', 'code', 'Source: target/census/shard-row181.md.'),
    (0x03ebe990, 'RegisterStartupByteSetting', '554889e55348', 'code', 'Source: target/census/shard-row181.md.'),
    (0x0608a599, 'DispatchSetupRecordWrapper', 'ff1519904208', 'code', 'Source: target/census/shard-row181.md.'),
    (0x00573507, 'ForwardSetupRecordCallback', 'ffe0cccccccc', 'code', 'Source: target/census/shard-row181.md.'),
    (0x0299dc8f, 'CreateRiverFlowSeedTexture', 'e83ce022ff48', 'code', 'Source: target/census/shard-row181.md.'),
    (0x0299dced, 'RequireRiverFlowCacheEffect', 'e8ceb2fa0048', 'code', 'Source: target/census/shard-row181.md.'),
    (0x062c60c4, 'CreateFlowCacheTileRoot', 'e8c7455afd48', 'code', 'River ancestry. Source: target/census/shard-row181.md.'),
    (0x062c6102, 'CreateFlowCacheTileView', 'e8793690fb48', 'code', 'River ancestry. Source: target/census/shard-row181.md.'),
    (0x0643dcd6, 'PrepareTerrainCacheAtlas', 'e8a507910248', 'code', 'Source: target/census/shard-row181.md.'),
    (0x0643dd8f, None, 'e89c0b910248', 'code', 'PrepareTerrainCacheAtlas second entry (0643DD8F). Source: target/census/shard-row181.md.'),
    (0x033042a0, 'InitializeStartupCpuRecordTables', '554889e54156', 'code', 'Source: target/census/shard-row181.md.'),
    (0x09e8dc40, 'RetailEngineSelectorStrideBits', '800000008000', 'data', 'Source: target/handoff-prim-formats.md.'),
    (0x09ec51a0, 'RetailAgcNumericLayoutTable', '000000000000', 'data', 'u64 entries. Source: target/handoff-prim-formats.md, target/handoff-prim-misc.md.'),
    (0x09ec5760, 'RetailAgcComponentBlockLayoutTable', '000000000000', 'data', 'Source: target/handoff-prim-formats.md.'),
    (0x09c85180, 'StreamingTextureSlotKeys', '36d9fa809612', 'data', 'Source: target/handoff-prim-menugaps.md.'),
)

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
    mapping = {}
    annotations = {}
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        if hashlib.sha256(elf).hexdigest() != EXPECTED_SHA256:
            raise ValueError('Unexpected disk ELF digest')
        header = struct.unpack_from('<16sHHIQQQIHHHHHH', elf)
        loads = [p for i in range(header[10]) if (p := struct.unpack_from(
            '<IIQQQQQQ', elf, header[5] + i*header[9]))[0] == 1]

        def check_original(ea, original):
            end = ea + len(original)
            offset = ea + 0x4000
            if not any(off - va == 0x4000 and va <= ea and end <= va + size
                       for _, _, off, va, _, size, _, _ in loads):
                raise ValueError(f'Not in ELF file mapping: {ea:#x}')
            if (ida_loader.get_fileregion_offset(ea) != offset or
                    ida_loader.get_fileregion_offset(end-1) != end-1+0x4000 or
                    ida_loader.get_fileregion_ea(offset) != ea):
                raise ValueError(f'Unexpected IDA ELF VA mapping at {ea:#x}')
            if elf[offset:offset+len(original)] != original or ida_bytes.get_bytes(ea, len(original)) != original:
                raise ValueError(f'Unexpected original bytes at {ea:#x}')
            return {'file_offset': f'{offset:#x}', 'original': original.hex()}

        for ea, name, raw, kind, note in WAVE1B_ROWS:
            mapping[ea] = check_original(ea, bytes.fromhex(raw))
            annotations[ea] = (name, note)

    planned_names = {}
    expected_lines = {}
    rows = {}
    preexisting = {}
    for ea, (name, note) in sorted(annotations.items()):
        flags = ida_bytes.get_flags(ea)
        head = ea
        current = ida_name.get_name(ea)
        role = name or 'comment-only'
        line = f'{role}. {note}'
        if ida_bytes.is_tail(flags):
            head = ida_bytes.get_item_head(ea)
            if not ida_bytes.is_data(ida_bytes.get_flags(head)):
                raise ValueError(f'Unexpected item tail at {ea:#x} in item {head:#x}')
            line = f'+{ea-head:#x} ({ea:#x}): {line}'
        elif name and (not current or ida_bytes.has_dummy_name(flags)):
            if verify:
                raise ValueError(f'Missing meaningful name at {ea:#x}')
            owner = ida_name.get_name_ea(ida_idaapi.BADADDR, name)
            if owner not in (ida_idaapi.BADADDR, ea) or name in planned_names.values():
                raise ValueError(f'Name collision for {name} at {ea:#x}: {owner:#x}')
            planned_names[ea] = name
        expected_lines.setdefault(head, []).append(line)
        rows[f'{ea:#x}'] = {'head': f'{head:#x}', 'role': role, 'evidence_line': line, **mapping[ea]}
        if current and not ida_bytes.has_dummy_name(flags):
            preexisting[f'{ea:#x}'] = current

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
        print(f'Wave 1b verified exact reopened names, repeatable comments and ELF mappings for {len(rows)} addresses')
    else:
        if not ida_loader.save_database(str(database), 0):
            raise RuntimeError(f'Unable to save {database}')
        receipt.write_text(json.dumps({
            'snapshot': snapshot,
            'named': [f'{ea:#x}' for ea in planned_names],
            'preexisting_names_kept': preexisting,
            'comment_heads_updated': len(planned_comments),
        }, indent=2) + '\n', encoding='utf-8')
        print(f'Wave 1b applied and saved {len(rows)} addresses ({len(planned_names)} newly named)')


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
