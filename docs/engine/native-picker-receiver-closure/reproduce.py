"""CPU-only original-ELF receiver/publication extraction; never runs the title.

Writes only evidence.json next to this file. References are accepted only on a
complete original FDE decode. The input address-point set is not all classes.
"""
from pathlib import Path
import argparse
import bisect
import csv
import hashlib
import importlib.util
import json
import struct
import subprocess
from typing import Any

import numpy as np
from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
BASE = 'e8fa0c0cd8dbd0665f9eef481cc47e1de3f37062'
SUPPLEMENT = '3a92b7cb6cf03e2f071c20efc2f3d63e2075ff68'
VPTRS = [int(x, 16) for x in '''A147580 A15C0B0 A1C3030 A1C3370
A1C37B0 A1C3AC0 A1C3DD0 A1C41E0 A38D858 A38DCF8 A38E198 A38E638
A38EAF8 A38EF98 A38F458 A38F918 A38FDD8 A284FB0 A2852C0'''.split()]
FUNCTIONS = '''01EB3210 0036E3F0 064C2BF0 064CF3D0 064AA440 061AAF10
061A5140 06239980 00396F20 00365050 003651F0 00365190 0154EE00
0820A170 08217AE0 03E9F500 036E01B0 03FB9710 0198FEC0 0472C820
06457520 06457710 044A1010 036DC7C0 036DC5F0 027B7710 027BA140
027BADC0 027BC2E0 00CFA460 00CFA830 03404E20 01A33610 05708C30
0570EEA0 02ADC5D0 02ADD0E0 02C26D90 00CD7EC0 00CDA560 00CDB5F0
00CDAFD0 00CD9B60 00CDB2A0 066FBAA0 066FBB00 066FEB00 0671DD60
080F9DF0 042A38A0 0283DB90 06457910 01963020 06221690 06246C10
06246C50 06246CA0 062491E0 00011550 061C0650 064C0B00 069A1170
04FC2740'''.split()
SITES = '''01EB3235 01EB3289 01EB3589 01EB35C9 01EB384D 0036E4D1
0036E56D 0036E577 0036E57D 0036E6B8 0036E80B 0036E84A
064C2C30 064C2C38 064C2CFB 064CF414 064CF438 064CF45B 064CF4F5
064CF500 064AA47A 064AA488 064AA62B 06239A8B 036E01D2 036E0711
036E071F 036E072B 036E0740 03FB9732 03FB9A4E 0472C82E 0472C830
0472C85A 0472C88C 06457719 0645772C 064576B2 064576E8 044A1041
00CFA67F 00CFAAAF 027BB03D 027BC606 05708D83 05708EF6 0570EFF7
0570F155 01A336F4 01A3385D 027B7938 027B7946 02ADC77F 02ADC7A1
02C27F50 02C27F72 02C27F74 02C27F93 042C2E69 042C2E70 042C2EBB
042C2EC9 042C58A4 042C58C5 042C5E00 042C5E21 042C6510 042C6533
042CD687 042CD69F 042CD6E9 042C33BA 042C33D1 042C52A2 042C52EB
042C58C9 042C5913 042C5E25 042C5E6F 042CD129 042CD189
0623AA24 0623AA53 0623AA60 0623AA75 0623AAA4 0196336C
06457944 064579BF 061C072D 0198FEE1 064C0B43 069A4589
037D4477 037D59FE 0623B77A 0623B888 0623B88F 0623B8A4 0623B8AE
0623B8B5 0623B8BC 061A5318 064AA48B 064AA636 064AA63D 064AA5B7
064AA64F 01EB37C6 0036E4DF 0036E4E6 064CF42D 064CF435 064CF438
04FCA606 04FCA62B 04FCA650 04FCA675 04FCA69A 04FCA6BF 04FCA6E4
04FCA709 04FCA72E 04FCA753 04FCA778 04FCA79D'''.split()
# Static publications recovered from the original initializer, not an all-writer claim.
POOL_ALIASES = [
    (1, 0xC31D4D0, 0x3E9F52A), (2, 0xD827180, 0x3E9F54D),
    (3, 0xDCECE80, 0x3E9F570), (4, 0xDCEBCB0, 0x3E9F593),
    (5, 0xC57ECE0, 0x3E9F5B6), (6, 0xC3B0B90, 0x3E9F5D9),
    (8, 0xD4B6160, 0x3E9F5FC), (9, 0xCD74858, 0x3E9F61F),
    (10, 0xC31D4E0, 0x3E9F642), (12, 0xD6663D8, 0x3E9F665),
    (13, 0xC31D4D8, 0x3E9F688), (14, 0xD51BF08, 0x3E9F6AB)]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--source-root', default='D:/SkylineVice')
    args = parser.parse_args()
    source = Path(args.source_root)
    spec = importlib.util.spec_from_file_location('original_elf', REPO/'tools/census/r52_u4/elf.py')
    assert spec and spec.loader
    el = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(el)
    assert hashlib.sha256(el.m).hexdigest() == ELF_SHA
    eh = next(p for p in el.PH if p[0] == 0x6474E550)
    va, off = eh[3], eh[2]
    assert el.m[off:off+4] == b'\x01\x1b\x03\x3b'
    ends = {}
    for i in range(struct.unpack_from('<I', el.m, off+8)[0]):
        pc, rel = struct.unpack_from('<ii', el.m, off+12+8*i)
        fde, start = va+rel, va+pc
        begin, size = struct.unpack('<iI', el.read(fde+8, 8))
        assert fde+8+begin == start
        ends[start] = start+size
    starts = sorted(ends)
    cache = {}

    def containing(site):
        i = bisect.bisect_right(starts, site)-1
        if i < 0:
            return None
        a = starts[i]
        return a if site < ends[a] else None

    def decoded(a):
        if a not in cache:
            raw = el.read(a, ends[a]-a)
            cache[a] = list(el.cs.disasm(raw, a))
            assert sum(x.size for x in cache[a]) == len(raw), f'{a:08X}'
        return cache[a]

    def exact(site):
        a = containing(site)
        assert a is not None, f'no FDE at{site:08X}'
        return next(x for x in decoded(a) if x.address == site)

    def span(site, before=5, after=12):
        a = containing(site)
        assert a is not None
        ins = decoded(a)
        i = next(i for i, x in enumerate(ins) if x.address == site)
        sel = ins[max(0, i-before):i+after+1]
        lo, hi = sel[0].address, sel[-1].address+sel[-1].size
        return dict(site=f'{site:08X}', fde_start=f'{a:08X}', fde_end=f'{ends[a]:08X}',
                    start=f'{lo:08X}', end=f'{hi:08X}', bytes=el.read(lo, hi-lo).hex(),
                    instructions=[el.fmt(x) for x in sel])

    def rip_census(targets):
        """All executable disp32 end candidates, then real-FDE validation.

        RIP displacement can precede immediate tails of size0/1/4. The selected
        instructions use those encodings; other address-computation/indirect
        aliases and literal-address writes are not covered by this census.
        """
        targets = set(targets)
        ts = np.array(sorted(targets), dtype=np.int64)
        hits = {}
        for start, end, offset in el.code_segments():
            for residue in range(4):
                n = (end-start-residue)//4
                ds = np.frombuffer(el.m, dtype='<i4', count=n, offset=offset+residue)
                positions = np.arange(n, dtype=np.int64)*4+start+residue+4
                base = positions+ds
                for tail in [0, 1, 4]:
                    for i in np.flatnonzero(np.isin(base+tail, ts)):
                        stop = int(positions[i]+tail)
                        a = containing(stop-1)
                        if a is None:
                            continue
                        for x in decoded(a):
                            if x.address+x.size != stop:
                                continue
                            for op in x.operands:
                                if op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP:
                                    target = stop+op.mem.disp
                                    if target in targets:
                                        hits[(target, x.address)] = dict(target=f'{target:08X}',
                                            site=f'{x.address:08X}', fde_start=f'{a:08X}',
                                            fde_end=f'{ends[a]:08X}', bytes=bytes(x.bytes).hex(),
                                            instruction=el.fmt(x), first_operand_is_target=(x.operands[0].type == X86_OP_MEM and x.operands[0].mem.base == X86_REG_RIP))
        return [hits[k] for k in sorted(hits)]

    # Raw loader-relocation records are preserved separately from resolved qwords.
    relocations = {}
    rela_tables = []
    for kind, at, sz in [('dynamic', 7, 8), ('plt', 23, 2)]:
        rva, size = el._tags.get(at, 0), el._tags.get(sz, 0)
        if not rva or not size:
            continue
        rela_tables.append(dict(kind=kind, va=f'{rva:08X}', size=size,
            sha256=hashlib.sha256(el.read(rva, size)).hexdigest()))
        for i in range(size//24):
            cell, info, addend = struct.unpack_from('<QQq', el.m, el.va2o(rva)+24*i)
            relocations.setdefault(cell, []).append(dict(table=kind, index=i,
                cell=f'{cell:08X}', info=f'{info:016X}', type=info & 0xFFFFFFFF,
                symbol=info >> 32, addend=f'{addend & ((1<<64)-1):08X}'))

    def cell(a):
        return dict(cell=f'{a:08X}', raw=el.read(a, 8).hex(), resolved=f'{el.q(a) or 0:08X}',
                    rela=relocations.get(a, []))

    entity_refs = rip_census(VPTRS)
    phase_refs = rip_census([0xBED1A50, 0xD03D868])
    writes = [x for x in phase_refs if x['first_operand_is_target']]
    assert [(x['target'], x['site']) for x in writes] == [
        ('0BED1A50', '03FB9A4E'), ('0D03D868', '036E072B'), ('0D03D868', '0472C85A')]
    assert not any(' lea ' in x['instruction'] for x in phase_refs)
    assert len(entity_refs) == 42
    assert exact(0x472C82E).op_str == 'eax, eax'
    assert exact(0x472C85A).op_str.endswith(', rax')
    assert exact(0x44A1041).mnemonic == 'jmp' and exact(0x44A1041).operands[0].imm == 0x472C820
    assert exact(0x6457719).operands[0].imm == 0x6457520
    assert exact(0x645772C).mnemonic == 'jmp' and exact(0x645772C).operands[0].imm == 0x3A4CA0
    assert exact(0x5708EF6).op_str == exact(0x570F155).op_str == 'qword ptr [rbx], rax'
    assert exact(0x5708D83).op_str == exact(0x570EFF7).op_str == 'byte ptr [rbx + 0x30], 0xc'
    assert exact(0x64CF45B).op_str == 'qword ptr [rax + 0x60]'
    assert exact(0x64CF4F5).op_str == 'qword ptr [rax], r13'
    assert exact(0x64AA47A).mnemonic == 'lock xadd'
    assert exact(0x64AA488).op_str == 'qword ptr [rdi], rbx'
    table = 0x9D2FB1C
    dispatch_cell = table+4*(0x2D-0x12)
    dispatch = table+struct.unpack('<i', el.read(dispatch_cell, 4))[0]
    assert dispatch_cell == 0x9D2FB88 and dispatch == 0x64C2CF6
    assert exact(0x64C2CFB).operands[0].imm == 0x64CF3D0
    assert exact(0x42C2EC9).op_str == 'qword ptr [rbp - 0x130], rdx'
    assert exact(0x42C2E70).op_str == 'esi, 0x692ac8f'
    assert exact(0x42C2EBB).operands[0].imm == 0x283DB90
    assert exact(0x64579BF).op_str.endswith(', 0x41f00000')
    assert exact(0x64CF435).op_str == 'r13d, r13d'
    assert exact(0x64CF438).op_str == 'rdi, qword ptr [r13 + 0x28]'
    assert exact(0x61A5318).mnemonic == 'lock add'
    assert 0xC186CE0 + 0xB98C * 0x20 == 0xC2F9E60
    assert exact(0x623B8A4).op_str.endswith(', 0xb98c')

    tables = []
    for v in VPTRS:
        slots = [cell(v+o) | {'offset': f'{o:X}'} for o in [0, 8, 0x238, 0x240]]
        assert all(any(rel['type'] == 8 for rel in c['rela']) for c in slots)
        tables.append(dict(address_point=f'{v:08X}', slots=slots,
            provenance='input-set table layout plus original references; not exclusive live receiver membership',
            reference_sites=[x['site'] for x in entity_refs if int(x['target'], 16) == v]))
    phase_tables = []
    for v in [0xA1BAE00, 0xA1BA650, 0xA2B8710]:
        assert el.q(v+0x28) == el.q(v+0x30) == 0x11550
        phase_tables.append(dict(address_point=f'{v:08X}',
            slots=[cell(v+o) | {'offset': f'{o:X}'} for o in [0, 8, 0x28, 0x30, 0x90, 0xB8]]))
    aliases = []
    for index, src, site in POOL_ALIASES:
        x = exact(site)
        op = x.operands[0]
        assert op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP
        assert x.address+x.size+op.mem.disp == 0xE799500+8*index
        aliases.append(dict(index=index, source=f'{src:08X}', destination=f'{0xE799500+8*index:08X}',
                            store=f'{site:08X}', span=span(site)))

    sites = set(int(x, 16) for x in SITES)
    sites.update(int(x['site'], 16) for x in entity_refs)
    sites.update(int(x['site'], 16) for x in writes)
    functions = set(int(x, 16) for x in FUNCTIONS)
    functions.update(containing(x) for x in sites)
    records, sources, missing = [], [], []
    for a in sorted(functions):
        assert a is not None and containing(a) == a
        instructions = decoded(a)
        raw = el.read(a, ends[a]-a)
        record = dict(va=f'{a:08X}', end=f'{ends[a]:08X}', size=len(raw),
            sha256=hashlib.sha256(raw).hexdigest(), bytes=raw.hex(), full_decode=True,
            control_transfers=[dict(site=f'{x.address:08X}', bytes=bytes(x.bytes).hex(), mnemonic=x.mnemonic,
                operand=x.op_str, direct_target=f'{x.operands[0].imm:08X}' if x.operands and x.operands[0].type == X86_OP_IMM else None)
                for x in instructions if x.mnemonic in ['call', 'jmp']])
        if len(raw) < 40000:
            record['instructions'] = [el.fmt(x) for x in instructions]
        else:
            record['limit'] = 'complete original bytes and FDE hash; selected decoded slices; not a pseudo-C export'
        records.append(record)
        text = f'{a:08X}'
        path = source/'target/pseudoc'/text[:2]/(text+'.c')
        if path.exists():
            data = path.read_bytes()
            sources.append(dict(path=path.relative_to(source).as_posix(), sha256=hashlib.sha256(data).hexdigest(), lines=len(data.splitlines())))
        else:
            missing.append(path.relative_to(source).as_posix())

    documents = []
    for name in ['README.md', 'contracts.tsv', 'names.tsv', 'reproduce.py']:
        path = HERE/name
        raw = path.read_bytes()
        canonical = raw.replace(b'\r\n', b'\n')
        relative = path.relative_to(REPO).as_posix()
        oid = subprocess.check_output(['git', 'hash-object', '--path='+relative, '--stdin'], input=raw, cwd=REPO).decode().strip()
        assert oid == hashlib.sha1(b'blob '+str(len(canonical)).encode()+b'\0'+canonical).hexdigest()
        documents.append(dict(path=relative, canonical_git_blob=oid,
            canonical_git_blob_sha256=hashlib.sha256(canonical).hexdigest()))
    rows = {}
    for name, width in [('contracts.tsv', 10), ('names.tsv', 4)]:
        with (HERE/name).open(encoding='utf-8', newline='') as f:
            table_rows = list(csv.reader(f, delimiter='\t'))
        assert all(len(row) == width for row in table_rows), name
        rows[name] = len(table_rows)-1
    assert rows == {'contracts.tsv': 29, 'names.tsv': 8}
    referenced = []
    for revision in [BASE, SUPPLEMENT]:
        path = 'docs/engine/native-picker-seal-callbacks/evidence.json'
        raw = subprocess.check_output(['git', 'show', revision+':'+path], cwd=REPO)
        referenced.append(dict(revision=revision, path=path, canonical_git_blob_sha256=hashlib.sha256(raw).hexdigest()))
    result: dict[str, Any] = dict(kind='static-picker-receiver-publication-checkpoint', original_elf_sha256=ELF_SHA,
        baseline=BASE, supplemental_camera=SUPPLEMENT, runtime='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542',
        runtime_observed=False, installed=False, canonical_names_applied=False,
        all_selected_receivers_closed=False, completed_ingress_reentrancy_closed=False,
        phase_queue_owner_all_lifecycle_identity_closed=False, phase_lifecycle_quiescence_closed=False,
        picker_camera_epoch_closed=False, deadlock_safe_capture_schedule_closed=False,
        whole_world_source_lifetime_closed=False, production_borrow_issuer_exists=False,
        phase_reset_value_closed=True, known_phase_query_slots_closed=True,
        picker_list_slot_bank_join_closed=False, visibility_producer_set_closed=False,
        original_fde_range_count=len(ends), rela_tables=rela_tables, entity_tables=tables,
        phase_tables=phase_tables, entity_reference_census=entity_refs, phase_reference_census=phase_refs,
        phase_destination_writes=writes, pool_aliases=aliases,
        rip_census_scope='exact input targets; all executable bytes; disp32 immediate tails0/1/4; accept only original FDE instruction; no arbitrary computed aliases',
        world_dispatch=dict(raw_phase_hex='2D', table_cell=f'{dispatch_cell:08X}', raw=el.read(dispatch_cell, 4).hex(), arm=f'{dispatch:08X}', filler='064CF3D0'),
        diagnostic_marker=cell(0xA3E9C98), functions=records,
        spans=[span(x) for x in sorted(sites)], sources=sources, missing_sources=missing,
        documents=documents, referenced_checkpoints=referenced,
        frontiers=[dict(id='R1', edge='admitted pool/visibility population -> canonical entity byte+30 pool -> completed final vptr -> +238/+240',
            concrete_sources='twelve03E9F500 aliases;conditional064AA440 relatedarms;escapedE6EF770/778 descriptorconsumers;phase+C versusC906408 indexedslot andindependent bank samples',
            gate=False, excluded='null-drawable constructor publications are not active ingress+48/+60 witnesses'),
            dict(id='R2', edge='lifecycle event1 teardown/event20 rebuild and configured0692AC8F incoming predecessors versus actual ingress/+90snapshot/+B8 camera readers',
                 concrete_sources='BED1A50 stale after0472C85A/06457710free;camera row042C2EC9 andincoming042C33BA/33D1;visibilityreset064C0B00/init069A1170;poolaliasreset04FC2740', gate=False),
            dict(id='independent-provider-order', task='t_3ba89701', gate=False, scope='not duplicated here')])
    assert result['diagnostic_marker']['raw'] == '0000000000000000' and not result['diagnostic_marker']['rela']
    result['counts'] = dict(functions=len(records), spans=len(sites), entity_tables=len(tables),
        phase_tables=len(phase_tables), entity_rip_references=len(entity_refs), phase_rip_references=len(phase_refs),
        phase_destination_writes=len(writes), pool_aliases=len(aliases), sources=len(sources),
        missing_sources=len(missing), contracts=rows['contracts.tsv'], aliases=rows['names.tsv'])
    (HERE/'evidence.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result['counts'], indent=2))
    print('static extraction complete; actual-receiver/lifecycle/camera/production gates remain false')


if __name__ == '__main__':
    main()
