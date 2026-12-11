"""Read-only original-ELF allocator/admission extraction; writes only evidence.json.
No title execution, IDA mutation, build or test suite. Paths are explicit lab inputs.
"""
from pathlib import Path
from typing import Any
import bisect
import csv
import hashlib
import importlib.util
import json
import struct
import subprocess
from capstone.x86_const import X86_OP_MEM, X86_OP_IMM, X86_REG_RIP

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = Path('D:/SkylineVice')
PARENT = '4189d5c3d5f7a962e0d070ee2b8bcc9595e76d91'
RESEARCH = 'e8fa0c0cd8dbd0665f9eef481cc47e1de3f37062'
RUNTIME = '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'

def sha(b):
    return hashlib.sha256(b).hexdigest()

def blob(revision, path):
    return subprocess.check_output(['git', 'show', revision + ':' + path], cwd=REPO)

def load(path, name):
    s = importlib.util.spec_from_file_location(name, path)
    m = importlib.util.module_from_spec(s)
    s.loader.exec_module(m)
    return m

# Explicit FDE entries. Never decode from an arbitrary selected byte.
FUNCTIONS = '''0627ABD0 0645C4D0 0036E3F0 0385A1C0 005D0100 003A4CA0
014A8520 028C6E80 064D2A90 064FE420 08B25B30 064DAA70
041C5820 044960D0 0078B340 00121560 0004FA10 00121380 000F1E00 00B88A10
03C55580 03C54F80 00FE6760 00FE65A0 01138580 0847E690 0847E8F0
03C53AA0 00892B20 03C54DC0 03C54E60 03C54D60 03C54F20
065CE370 01426170 02C3DDB0 08480900 04495D20 00892BC0 0847FB20
045411C0 019DE5D0 02082F20 03C55280 03C552E0 08391290 083912C0
03C54AA0 03C553A0 03C553E0 02BBCBB0 0551FC40 00892C00 03C54E50
084815F0 08ABEE10 000E80B0 0013A7B0 045AF240 0013A830
042CDB00 042DA570 0283DB90 06089790 03C53A40 089FDD80
089FDDE0 089FDE70 089FDF10 089FDFA0 089FE030 089FE0C0 089FE150
01289020 01ABD090 022C7820 022D4EF0 0246E290 0626C080 0669C620'''.split()
# These entries are discovered by FDE containment below, not guessed adjacent starts.
SITES = '''042CDEFF 042CE4BE 042E7B8D 042E7BD4 0283DF9B
08ABEF63 08ABEFBD 08ABEFD8 000E8169 000E81A9 000E81C6
08481667 084816D4 084817B8 08481DD3
041C5B57 041C5B74 041C6412 041C64D9 041C6560 0449624F
03C53AD8 03C53ADB 03C53ADF 03C54E92 03C55034 03C55043
003A4CF9 003A4DC4 003A4E28 003A4D29
02C3DE36 02C3DE48 02C3DE63 02C3DE86 02C3DEA2 02C3DFD8
04495DA4 04495DAB 04495DB2 041C60C3 041C63F4
03C55304 03C552C9 03C55438 03C553CF 04496538 04496679
08385BEC 08385D7F 08D53451 08D53586 065654F6 08A1CD07
0608B465 0004FC49 0004FD1F 0004FF37
0013A7B6 0013A819 045AF257 089FDD32 00121518'''.split()
# Constructor-proved address points. Slot candidates are not derived by subtraction.
TABLES = {
    0xA3D90C8: 'configured main heap; final store041C5B74',
    0xA3D9388: 'intermediate mainheap constructor vptr041C5B50; not final registered type',
    0xA3DA2A8: 'locking forwarding wrapper; store03C53AD8',
    0xA3D89E8: 'cached-key parent wrapper; store03C54E92',
    0xA3D9908: 'stack allocator composite; store02C3DE36',
    0xA3D9648: 'watchdog TLS-AD8 wrapper; store04495DA4',
    0xA3D97A8: 'configured command-storage allocator; store041C60C3',
    0xA3D8CA8: '2368-byte factory type; store03C55304',
    0xA3D8F68: 'base big block type; constructor03C54AA0 and041C5A27',
    0xA3D9228: 'slab-capable type; final store03C55438',
    0xA3D94E8: 'worker/stack linear allocator, not current TLS-140;08481667..D4',
    0xA1B7E90: 'scheduler type; store042CDEFF',
}


def main():
    parent = load(REPO / 'docs/engine/native-picker-provider-order/reproduce.py', 'provider')
    e, ends = parent.title_helpers()
    assert sha(e.m) == SHA
    starts = sorted(ends)
    def owner(site):
        a = starts[bisect.bisect_right(starts, site)-1]
        assert a <= site < ends[a], hex(site)
        return a
    selected = {int(a, 16) for a in FUNCTIONS if int(a, 16) in ends}
    requested_missing = [a for a in FUNCTIONS if int(a, 16) not in ends]
    selected.update(owner(int(a, 16)) for a in SITES)
    # Methods actually present in the exact tables, retaining ABI +0/+10/+30/+D0/+E8.
    for base in TABLES:
        for off in (0, 0x10, 0x30, 0xD0, 0xE8):
            target = e.REL.get(base+off)
            if target in ends:
                selected.add(target)
    insns = {}
    functions = []
    sources = []
    missing = []
    for a in sorted(selected):
        raw = e.read(a, ends[a]-a)
        ins = list(e.cs.disasm(raw, a))
        assert ins and ins[-1].address+ins[-1].size == ends[a], hex(a)
        insns[a] = ins
        row = dict(start=f'{a:08X}', end=f'{ends[a]:08X}', size=len(raw),
                   sha256=sha(raw), bytes=raw.hex(), full_decode=True,
                   transfers=[dict(site=f'{x.address:08X}', instruction=e.fmt(x), bytes=bytes(x.bytes).hex())
                              for x in ins if x.mnemonic in ('call', 'jmp')])
        if len(raw) <= 32768:
            row['instructions'] = [e.fmt(x) for x in ins]
        else:
            row['limit'] = 'Full bytes/hash/decode and all transfers; selected site windows below; not a full inline instruction listing.'
        functions.append(row)
        p = ROOT / 'target/pseudoc' / f'{a:08X}'[:2] / f'{a:08X}.c'
        if p.exists():
            sources.append(dict(path=str(p.relative_to(ROOT)), raw_sha256=sha(p.read_bytes())))
        else:
            missing.append(f'{a:08X}')
    windows = []
    for text in SITES:
        site = int(text,16)
        a = owner(site)
        ins = insns[a]
        i = next(i for i,x in enumerate(ins) if x.address == site)
        window = ins[max(0,i-8):i+9]
        raw = e.read(window[0].address, window[-1].address+window[-1].size-window[0].address)
        windows.append(dict(site=text, fde=f'{a:08X}', first=f'{window[0].address:08X}',
                            end=f'{window[-1].address+window[-1].size:08X}',
                            sha256=sha(raw), bytes=raw.hex(), instructions=[e.fmt(x) for x in window]))
    def at(site):
        return next(x for x in insns[owner(site)] if x.address == site)
    assert at(0x645C6DC).mnemonic == 'call'
    assert at(0x36E765).operands[0].imm == at(0x36E7B2).operands[0].imm == 0x14A8520
    assert at(0x36E4CA).mnemonic == 'xchg'
    assert at(0x14A8622).mnemonic == 'lock cmpxchg'
    assert at(0x14A8611).mnemonic == 'jg', 'capacity comparison is signed32'
    assert at(0x14A8667).mnemonic == 'int'
    assert at(0x3C53ADF).operands[0].imm == 0x3C54F80
    assert at(0x892B76).operands[0].mem.disp == 0xD0
    assert at(0x3C54E0D).operands[0].mem.disp == 0xE8
    assert e.q(0x9EA29B0) == 16
    assert e.REL[0xA1B7EB8] == 0x13A7B0 and e.REL[0xA1B7EC0] == 0x45AF240
    assert e.REL[0xA1BAE90] == 0x36E3F0
    assert at(0x13A7B6).operands[1].imm == 0x200000
    assert at(0x13A819).operands[0].mem.disp == -0xF0
    assert at(0x45AF257).operands[0].mem.disp == -0xF0
    # No -140 store in these actual bracket leaves; not a title-wide scope-balance proof.
    for a in (0x13A7B0,0x45AF240,0x13A830,0x627ABD0,0x645C4D0,0x36E3F0,0x385A1C0,0x84815F0,0x8ABEE10):
        assert not any(x.operands and x.operands[0].type == X86_OP_MEM
                       and x.operands[0].mem.disp == -0x140
                       and e.cs.reg_name(x.operands[0].mem.base) not in ('rbp','rsp')
                       and x.mnemonic.startswith('mov')
                       for x in insns[a])
    table_rows = []
    for base, proof in TABLES.items():
        offsets = (0x28,0x30,0x88) if base == 0xA1B7E90 else (0,0x10,0x30,0xC8,0xD0,0xE8)
        table_rows.append(dict(address_point=f'{base:08X}', constructor_evidence=proof,
            slots=[dict(offset=f'{off:X}', cell=f'{base+off:08X}', raw=e.read(base+off,8).hex(),
                        relocation_type='R_X86_64_RELATIVE', addend=f'{e.REL[base+off]:08X}')
                   for off in offsets]))
    # Deliberately restricted to the four class0 producer/reset base addresses; not all aliases/writers.
    refs = parent.rip_census(e, ends, [0xE639D00,0xE639DD0,0xE639E30,0xE639E60])
    holder_refs = parent.rip_census(e, ends, [0xE0EEF38,0xE0EEF60,0xE5458E0])
    holder_owners = sorted({int(x['owner'],16) for x in holder_refs})
    holder_owner_pins = [dict(start=f'{a:08X}',end=f'{ends[a]:08X}',
        sha256=sha(e.read(a,ends[a]-a)),
        limit='Complete decode checked by RIP collector; full bytes only if also a selected function above.')
        for a in holder_owners]
    provider_ranges = {
        'third_party/KytyPS5/src/libs/libKernel.cpp': [(983,1051),(1066,1107),(1195,1245),(3618,3628),(3655,3681)],
        'third_party/KytyPS5/src/kernel/pthread.cpp': [(1237,1295),(1391,1466),(2972,3024)],
        'third_party/KytyPS5/src/loader/runtimeLinker.cpp': [(825,829),(973,997),(1025,1029),(1420,1438),(1580,1603),(1623,1666)],
        'third_party/KytyPS5/src/loader/elf.h': [(45,52)],
        'third_party/KytyPS5/src/loader/elf.cpp': [(300,312)],
    }
    providers = []
    for path, ranges in provider_ranges.items():
        b = blob(RUNTIME, path)
        lines = b.decode().splitlines()
        providers.append(dict(path=path, revision=RUNTIME, canonical_git_blob_sha256=sha(b),
            excerpts=[dict(first=lo,last=hi,lines=lines[lo-1:hi]) for lo,hi in ranges]))
    references = []
    for revision, prefix, names in [
        (PARENT,'docs/engine/native-picker-provider-order',['README.md','contracts.tsv','names.tsv','reproduce.py','evidence.json']),
        (RESEARCH,'docs/engine/native-world-lifetime-contract',['README.md']),
        (RESEARCH,'docs/engine/native-world-capture-seal',['README.md']),
    ]:
        for name in names:
            path = prefix+'/'+name
            b = blob(revision,path)
            references.append(dict(revision=revision,path=path,canonical_git_blob_sha256=sha(b)))
    # Preserve the selected original guest libc pin from the completed provider join without redoing it.
    prior = json.loads(blob(PARENT,'docs/engine/native-picker-provider-order/evidence.json'))
    libc = parent.Image(ROOT/'target/ps5-boot-input/sce_module/libc.prx')
    title = parent.Image(ROOT/'_decomp/ps5-retail/eboot.elf')
    signal_nids = ['VADc3MNQ3cM','il03nluKfMk','Qhv5ARAoOEc','WkwEd3N7w0Y']
    imports = []
    np = parent.Image(ROOT/'target/ps5-boot-input/sce_module/libSceNpCppWebApi.prx')
    for image in (title,libc,np):
        imports.append(dict(path=str(image.path), sha256=sha(image.carrier),
            selected_symbols=[s for s in image.symbols if any(s['name'].startswith(n+'#') for n in signal_nids)],
            limitation='This artifact symbol inventory only; other modules, dynamic registration and installed handlers are not excluded.'))
    assert all(not any(s['name'].startswith('il03nluKfMk#') for s in image.symbols) for image in (title,libc,np))
    assert struct.unpack_from('<H',title.b,16)[0] == 0xFE10
    assert all(struct.unpack_from('<H',image.b,16)[0] == 0xFE18 for image in (libc,np))
    named_raise_refs = subprocess.check_output(['git','grep','-n','KernelRaiseException',RUNTIME,'--','third_party/KytyPS5/src'],cwd=REPO).decode().splitlines()
    out: dict[str, Any] = dict(kind='bounded-static-allocator-source-admission-frontier', original_elf_sha256=SHA,
        parent_evidence_commit=PARENT, runtime_source=RUNTIME, runtime_observed=False, installed=False,
        production_borrow_issuer_exists=False, selected_allocator_for_every_snapshot_closed=False,
        all_lock_holders_progress_closed=False, class0_all_snapshot_capacity_closed=False,
        async_handler_exclusion_closed=False, provider_teardown_quiescence_closed=False,
        deadlock_safe_capture_schedule_closed=False,
        functions=functions, windows=windows, allocator_tables=table_rows, sources=sources,
        missing_pseudoc_full_original_functions=missing,
        requested_labels_not_original_fde_starts=requested_missing,
        class_base_references=refs, holder_base_references=holder_refs,
        holder_original_fde_pins=holder_owner_pins,
        holder_reference_scope='Explicit RIP bases E0EEF38/E0EEF60/E5458E0; not arbitrary alias or complete held interval/callback closure.',
        provider_named_raise_references=named_raise_refs,
        signal_path_selected_for_picker=False,
        original_elf_types=[dict(path=str(image.path),elf_type=hex(struct.unpack_from('<H',image.b,16)[0])) for image in (title,libc,np)],
        class_reference_scope='Explicit RIP refs to four exact bases, complete FDE decode validation; no escaped/computed pointer writer census.',
        provider_sources=providers, upstream_git_blobs=references,
        inherited_original_lle_pin=prior['libc']['extracted_elf'], signal_import_inventory=imports,
        sizing=dict(alignment=16, max_u8_count=255, rows112_max_bytes=255*112,
                    rows96_max_bytes=255*96, snapshot_pair_max_bytes=255*(112+96),
                    two_call_padding_without_interleaving_max=15,
                    two_call_local_padding_with_interleaving_max=30,
                    note='Conditional bound for this pair only, not a reservation or shared-epoch bound; exact cursor addition and comparison are signed32 in original.'),
        remaining_edges=[
            dict(id='A1',site='084817B8;08ABEFBD;0645C6DC;005D012C',
                 edge='Worker inherited current allocator and earlier phase callbacks reach non-null -140 arm; -AD8 worker scratch is a different cell.',gate=False),
            dict(id='A2',site='003A4DC4;03C55034/43;00892B57/76;03C54DF1/E0D',
                 edge='Shared/exclusive writer-preferring list lock -> forwarding E5458E0 when TLS-F0bit0clear -> selected parentD0/E8; other wrapper holders allocate/free through mainheap waits. Scheduler recordD8bit200000 sets lock-skip flag without proving E5458E0 ownership.',gate=False),
            dict(id='A3',site='064FE4E6;028C7E89;0036E765/7B2;014A8662/667',
                 edge='Shared finite class0 cursor has no all-consumer pre-close reservation; exhaustion enters wait/trap/retry with no guaranteed progressing owner.',gate=False),
            dict(id='A4',site='libKernel.cpp1007-1028/1195-1245;runtimeLinker.cpp1623-1663',
                 edge='Conditional Windows APC guest handler (no selected static import from three inventoried artifacts), detached shared-TCB concurrency, and shared-module fini holder need actual installed handler/lifecycle selection or exclusion.',gate=False),
        ])
    out['documents'] = []
    for name in ('README.md','contracts.tsv','names.tsv','reproduce.py'):
        b = (HERE/name).read_bytes().replace(b'\r\n',b'\n')
        out['documents'].append(dict(path=name,canonical_git_lf_sha256=sha(b)))
    for name,width in [('contracts.tsv',10),('names.tsv',4)]:
        with (HERE/name).open(encoding='utf-8',newline='') as f:
            rows = list(csv.reader(f,delimiter='\t'))
        assert all(len(row)==width for row in rows),name
        out['documents'].append(dict(path=name,rows=len(rows)-1,width=width))
    out['counts'] = dict(functions=len(functions),windows=len(windows),tables=len(table_rows),
                         source_hashes=len(sources),missing_exports=len(missing),class_base_references=len(refs),
                         holder_base_references=len(holder_refs),holder_fdes=len(holder_owners))
    (HERE/'evidence.json').write_text(json.dumps(out,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(out['counts'],indent=2))
    print('Bounded exact-frontier deliverable; all seven production/progress gates false.')

if __name__ == '__main__':
    main()
