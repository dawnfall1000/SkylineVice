"""Read-only original ELF analysis. No title execution or IDA mutation.
Canonical Git blob sealing is distinct from raw source/ELF fingerprints.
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
import numpy as np
from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
BASE = '1909055378555a221399c0ef6543b10d0c77ab8c'

def load():
    spec = importlib.util.spec_from_file_location('original', REPO/'tools/census/r52_u4/elf.py')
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
    return el, ends

class Analysis:
    def __init__(self):
        self.el, self.ends = load()
        self.starts = sorted(self.ends)
        self.cache = {}
    def containing(self, site):
        i = bisect.bisect_right(self.starts, site)-1
        a = self.starts[i] if i >= 0 else None
        return a if a is not None and site < self.ends[a] else None
    def decoded(self, a):
        if a not in self.cache:
            raw = self.el.read(a, self.ends[a]-a)
            self.cache[a] = list(self.el.cs.disasm(raw, a))
            assert sum(x.size for x in self.cache[a]) == len(raw), f'{a:08X}'
        return self.cache[a]
    def exact(self, site):
        return next(x for x in self.decoded(self.containing(site)) if x.address == site)
    def span(self, site, before=6, after=14):
        a = self.containing(site)
        ins = self.decoded(a)
        i = next(i for i, x in enumerate(ins) if x.address == site)
        sel = ins[max(0, i-before):i+after+1]
        lo, hi = sel[0].address, sel[-1].address+sel[-1].size
        return dict(site=f'{site:08X}', fde_start=f'{a:08X}', fde_end=f'{self.ends[a]:08X}',
                    start=f'{lo:08X}', end=f'{hi:08X}', bytes=self.el.read(lo, hi-lo).hex(),
                    instructions=[self.el.fmt(x) for x in sel])
    def refs(self, lo, hi):
        hits = {}
        for start, end, offset in self.el.code_segments():
            for residue in range(4):
                n = (end-start-residue)//4
                ds = np.frombuffer(self.el.m, dtype='<i4', count=n, offset=offset+residue)
                positions = np.arange(n, dtype=np.int64)*4+start+residue+4
                base = positions+ds
                for tail in [0, 1, 4]:
                    for i in np.flatnonzero((base+tail >= lo) & (base+tail < hi)):
                        stop = int(positions[i]+tail)
                        a = self.containing(stop-1)
                        if a is None:
                            continue
                        for x in self.decoded(a):
                            if x.address+x.size != stop:
                                continue
                            for op in x.operands:
                                if op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP:
                                    target = stop+op.mem.disp
                                    if lo <= target < hi:
                                        hits[(target, x.address)] = dict(target=f'{target:08X}', site=f'{x.address:08X}',
                                            fde_start=f'{a:08X}', fde_end=f'{self.ends[a]:08X}', bytes=bytes(x.bytes).hex(),
                                            instruction=self.el.fmt(x))
        return [hits[k] for k in sorted(hits)]
    def displacement_refs(self, values):
        """Literal disp32 candidates accepted only on complete original FDEs.
        Matching constants alone do not prove the base is the scene context.
        """
        hits = {}
        for disp in values:
            needle = struct.pack('<i', disp)
            for lo, hi, off in self.el.code_segments():
                raw = self.el.m[off:off+hi-lo]
                pos = raw.find(needle)
                while pos >= 0:
                    f = self.containing(lo+pos)
                    if f is not None:
                        for x in self.decoded(f):
                            if x.address <= lo+pos < x.address+x.size and any(o.type == X86_OP_MEM and o.mem.disp == disp for o in x.operands):
                                hits[x.address] = dict(site=f'{x.address:08X}', fde_start=f'{f:08X}', fde_end=f'{self.ends[f]:08X}',
                                    displacement=f'{disp:X}', bytes=bytes(x.bytes).hex(), instruction=self.el.fmt(x),
                                    context_identity_joined=f in [0x10DB7A0, 0x8BF2680])
                    pos = raw.find(needle, pos+1)
        return [hits[k] for k in sorted(hits)]
    def callers(self, target):
        out = []
        for site, call in self.el.calls_to(target):
            a = self.containing(site)
            if a is None:
                continue
            x = next((x for x in self.decoded(a) if x.address == site), None)
            if x is not None and x.mnemonic in ['call', 'jmp'] and x.operands[0].type == X86_OP_IMM and x.operands[0].imm == target:
                out.append(dict(site=f'{site:08X}', fde_start=f'{a:08X}', instruction=self.el.fmt(x)))
        return out

FUNCTIONS = '''06239980 08BEFEE0 08BF03B0 08BF2490 08BF2680 010DB7A0
010E2A70 010E2A30 00365AD0 061A5140 061AAF10 064CF3D0 064AA440
00396F20 03FB9710 03FBA350 0198FEC0 061C0650 064C2BF0 0036E3F0
064579E0 03837000 064FE420 08BCFDC0 08BD3A50 08BD4040
0197D3B0 0197DD10 06419CC0 08302290'''.split()
SITES = '''0623AE78 0623B86C 0623B87A 0623B888 0623B88F 0623B8A4
0623B8B5 0623B8AE 0623B8BC 08BF0152 08BF0159 08BF09A4 08BF0A03
08BF0B20 08BF0B2F 08BF0B5D 08BF0B61 08BF0B6D 08BF0B71
08BF0C31 08BF0C51 08BF0CDE 08BF0CEF 08BF0D00 08BF0D11 08BF0D22 08BF0D4E
08BF25A1 08BF25A8 08BF25E1 08BF25F1 08BF25F5
08BF26D8 08BF26ED 08BF26FB 08BF2702 08BF2709 08BF2710 08BF2717
08BF274C 08BF275B 08BF2771 08BF278E 08BF2795 08BF27A7
08BF27BE 08BF27C5 08BF27DC 08BF27F7 010E0907 010E0925 010E092F
010E093A 010E0A2F 010E0A3E 010E224A 010E2026 010E2034
010E2727 010E285B 010E285E 010E2865 010E2869 010E2489
03FB976A 03FB976F 03FB99C2 03FB99D5 03FBA374 03FBA37D 03FBA382 03FBA39E
03FBA3B9 03FBA3C7 03FBA3E2 03FBA3FC 061C06EC 061C0704 061C072D
064C2C22 0036E4DF 0036E4E6 0198FEE1 064CF435 064CF438 064CF45B
064FE7E5 08BCFDFD 08BD3B19 08BD4191 08BD438F 08BD4583 08BD476A 08BD495C'''.split()
FALSE_GATES = '''all_selected_receivers_closed completed_ingress_reentrancy_closed
visibility_producer_set_closed selected_mask_pass_nonnull_active_invariant_closed
picker_list_slot_bank_join_closed picker_camera_epoch_closed phase_lifecycle_quiescence_closed
deadlock_safe_capture_schedule_closed whole_world_source_lifetime_closed production_borrow_issuer_exists'''.split()

def collect(a):
    e = a.el
    descriptor_refs = a.refs(0xE6EF760, 0xE6EF79C)
    prefix_refs = a.refs(0xE6EEB90, 0xE6EEB91)
    bank_refs = a.refs(0xE6B6FE8, 0xE6B6FEC)
    bank_writes = []
    for r in bank_refs:
        x = a.exact(int(r['site'], 16))
        if x.mnemonic == 'mov' and x.operands[0].type == X86_OP_MEM and x.operands[0].mem.base == X86_REG_RIP:
            bank_writes.append(r)
    expected_writes = [0x64FE7E5, 0x8BCFDFD, 0x8BD3B19, 0x8BD4191, 0x8BD438F, 0x8BD4583, 0x8BD476A, 0x8BD495C]
    assert [int(r['site'], 16) for r in bank_writes] == expected_writes
    for site in expected_writes:
        if site == 0x8BCFDFD:
            continue
        x = a.exact(site)
        reg = x.reg_name(x.operands[1].reg)
        ins = a.decoded(a.containing(site))
        i = next(i for i, t in enumerate(ins) if t.address == site)
        assert ins[i-1].mnemonic == 'sub' and ins[i-1].op_str.startswith(reg+', dword ptr [rip')
        assert any(t.mnemonic == 'mov' and t.op_str == reg+', 1' for t in ins[max(0, i-20):i])
    disp_refs = a.displacement_refs(range(0x28560, 0x285A0, 8))
    assert sum(r['context_identity_joined'] for r in disp_refs) == 6
    helper_calls = a.callers(0x8BF2490)
    assert len(helper_calls) == 8 and all(r['fde_start'] == '08BF03B0' for r in helper_calls)
    expected = {
        0x623AE78: 'r12, [rip + 0x848c381]',
        0x8BF2771: 'qword ptr [rax + 0x28560]',
        0x8BF278E: 'rax, qword ptr [rax + 0x28578]',
        0x8BF27BE: 'r8, qword ptr [rax + 0x28588]',
        0x8BF27C5: 'rax, qword ptr [rax + 0x28590]',
        0x10E2489: 'qword ptr [rax + 0x28568]',
        0x10E2026: 'qword ptr [rbx + rcx], rax',
        0x10E2034: 'dword ptr [rbx + rcx + 0xc], r11d',
        0x10E2865: 'qword ptr [r10 + rax], r9',
        0x10E2869: 'dword ptr [r10 + rax + 0xc], r8d',
        0x3FB99D5: 'dword ptr [r14 + 0xc], eax',
        0x3FBA39E: 'qword ptr [r15 + 0x10], rbx',
        0x3FBA3C7: 'qword ptr [r15 + 0x10], rbx',
        0x61C072D: 'dword ptr [r15 + rdx*4 + 0x1d0], ebx',
        0x64CF435: 'r13d, r13d',
        0x64CF438: 'rdi, qword ptr [r13 + 0x28]',
    }
    for site, operand in expected.items():
        assert a.exact(site).op_str == operand, (hex(site), a.exact(site).op_str)
    assert a.exact(0x8BF2795).mnemonic == 'lock xadd'
    assert a.exact(0x8BF27DC).mnemonic == 'lock cmpxchg16b'
    assert a.exact(0x8BF27F7).mnemonic == 'lock inc'
    assert a.exact(0x3FB99C2).operands[0].imm == 0x3FBA350
    assert a.exact(0x3FB976A).op_str == 'edi, 7'
    assert a.exact(0x3FB976F).op_str == 'rsi, r14'
    for x in a.decoded(0x3FB9710):
        if 0x3FB976F < x.address < 0x3FB99C2:
            assert x.mnemonic != 'call'
            _, writes = x.regs_access()
            assert not ({x.reg_name(r) for r in writes} & {'rdi', 'edi', 'di', 'dil', 'rsi', 'esi', 'si', 'sil'})
    assert e.q(0xA1BAEA8) == 0x64579E0
    assert 0xC186CE0 + 0xB98C*0x20 == 0xC2F9E60
    assert 0xC171510 + 0x157C*0x10 == 0xC186CD0
    assert 0xE6EF770-0xE6C7200 == 0x28570
    assert 0xE6EF770-0xE6EEB90 == 0xBE0
    # Retain exact raw loader records; do not replace RELA with resolved qwords.
    relocations = {}
    rela_tables = []
    for kind, at, sz in [('dynamic', 7, 8), ('plt', 23, 2)]:
        va, size = e._tags.get(at, 0), e._tags.get(sz, 0)
        if not va or not size:
            continue
        rela_tables.append(dict(kind=kind, va=f'{va:08X}', size=size, sha256=hashlib.sha256(e.read(va, size)).hexdigest()))
        for i in range(size//24):
            cell, info, addend = struct.unpack_from('<QQq', e.m, e.va2o(va)+24*i)
            if cell in [0xA1BAEA8, 0xA1BAE90]:
                relocations.setdefault(cell, []).append(dict(table=kind, index=i, cell=f'{cell:08X}',
                    info=f'{info:016X}', type=info & 0xFFFFFFFF, symbol=info >> 32,
                    addend=f'{addend & ((1<<64)-1):08X}'))
    cells = [dict(cell=f'{v:08X}', raw=e.read(v, 8).hex(), resolved=f'{e.q(v):08X}', rela=relocations[v]) for v in [0xA1BAEA8, 0xA1BAE90]]
    sites = {int(s, 16) for s in SITES}
    sites.update(int(r['site'], 16) for r in descriptor_refs + prefix_refs + bank_writes + disp_refs)
    functions = {int(s, 16) for s in FUNCTIONS}
    functions.update(a.containing(s) for s in sites)
    records, sources, missing = [], [], []
    for va in sorted(functions):
        assert va is not None and a.containing(va) == va
        ins = a.decoded(va)
        raw = e.read(va, a.ends[va]-va)
        record = dict(va=f'{va:08X}', end=f'{a.ends[va]:08X}', size=len(raw),
            bytes=raw.hex(), sha256=hashlib.sha256(raw).hexdigest(), full_decode=True,
            control_transfers=[dict(site=f'{x.address:08X}', mnemonic=x.mnemonic, operand=x.op_str,
                bytes=bytes(x.bytes).hex(), direct_target=f'{x.operands[0].imm:08X}' if x.operands and x.operands[0].type == X86_OP_IMM else None)
                for x in ins if x.mnemonic in ['call', 'jmp']])
        if len(raw) < 40000:
            record['instructions'] = [e.fmt(x) for x in ins]
        else:
            record['limit'] = 'Complete original FDE bytes, full decode and control transfers; selected spans, not full printed assembly/pseudo-C'
        records.append(record)
        name = f'{va:08X}'
        path = Path('D:/SkylineVice/target/pseudoc')/name[:2]/(name+'.c')
        if path.exists():
            raw = path.read_bytes()
            sources.append(dict(path='target/pseudoc/'+name[:2]+'/'+name+'.c', sha256=hashlib.sha256(raw).hexdigest(), lines=len(raw.splitlines())))
        else:
            missing.append('target/pseudoc/'+name[:2]+'/'+name+'.c')
    baseline = []
    baseline_content = {}
    for name in ['README.md', 'contracts.tsv', 'names.tsv', 'evidence.json', 'reproduce.py']:
        path = 'docs/engine/native-picker-receiver-closure/'+name
        raw = subprocess.check_output(['git', 'show', BASE+':'+path], cwd=REPO)
        baseline_content[path] = raw
        baseline.append(dict(revision=BASE, path=path, canonical_git_blob_sha256=hashlib.sha256(raw).hexdigest()))
    prior = json.loads(baseline_content['docs/engine/native-picker-receiver-closure/evidence.json'])
    assert prior['counts']['functions'] == 69 and prior['counts']['spans'] == 167
    for document in prior['documents']:
        raw = baseline_content[document['path']]
        assert hashlib.sha256(raw).hexdigest() == document['canonical_git_blob_sha256']
        assert hashlib.sha1(b'blob '+str(len(raw)).encode()+b'\0'+raw).hexdigest() == document['canonical_git_blob']
    documents, counts = [], {}
    for name in ['README.md', 'contracts.tsv', 'names.tsv', 'reproduce.py']:
        path = HERE/name
        raw = path.read_bytes()
        canonical = raw.replace(b'\r\n', b'\n')
        relative = path.relative_to(REPO).as_posix()
        oid = subprocess.check_output(['git', 'hash-object', '--path='+relative, '--stdin'], input=raw, cwd=REPO).decode().strip()
        assert oid == hashlib.sha1(b'blob '+str(len(canonical)).encode()+b'\0'+canonical).hexdigest()
        documents.append(dict(path=relative, canonical_git_blob=oid, canonical_git_blob_sha256=hashlib.sha256(canonical).hexdigest()))
    for name, width in [('contracts.tsv', 10), ('names.tsv', 4)]:
        rows = list(csv.reader((HERE/name).open(encoding='utf-8', newline=''), delimiter='\t'))
        assert all(len(r) == width for r in rows)
        assert len({r[0] for r in rows[1:]}) == len(rows)-1
        counts[name] = len(rows)-1
    assert counts == {'contracts.tsv': 21, 'names.tsv': 8}
    result = dict(kind='static-picker-escaped-batch-source-and-slot-publication-checkpoint', original_elf_sha256=ELF_SHA,
        baseline=BASE, runtime='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542', runtime_observed=False,
        installed=False, canonical_names_applied=False, escaped_batch_append_path_closed=True,
        picker_slot_publication_structural_join_closed=True,
        gate_qualification='Structural completed-registration relation and original batch path only; not all actual receivers, bank interval or source lifetime',
        **{g:False for g in FALSE_GATES},
        original_fde_range_count=len(a.ends), functions=records, spans=[a.span(s) for s in sorted(sites)],
        descriptor_rip_references=descriptor_refs, prefix_address_references=prefix_refs,
        descriptor_literal_displacement_references=disp_refs,
        bank_rip_references=bank_refs, bank_direct_writes=bank_writes, payload_helper_direct_calls=helper_calls,
        reference_scope='Executable candidate scanning then full original FDE instruction validation; RIP disp32 tails0/1/4 and selected literal displacements; arbitrary computed aliases not exhausted',
        rela_tables=rela_tables, cells=cells, sources=sources, missing_sources=missing,
        baseline_documents=baseline, documents=documents,
        source_graph=[
            dict(edge='primary descriptor -> batch append', path='06239980 S+28578 ->08BF278E/2795/27A7', closed=True),
            dict(edge='secondary descriptor -> 16-byte span/count receipt', path='08BF27BE/C5/DC/F7', closed=True),
            dict(edge='batch selected payload -> entity', path='08BF26FB ->010E0925 ->mode50:010E2727/2865 or mode8:010E224A/2026', closed=True, limit='Reader/layout relation only; actual writer/population/finaltype not closed'),
            dict(edge='payload population -> canonical entity final vptr', id='M1', closed=False,
                 source='N+40/50/58/48/60/68/80/88 ->P+8 orP+50;freshingressE799500 andrelatedE76F6F0 record+18/+20'),
            dict(edge='registered phase+C -> workindex physical slot', path='03FB99C2/99D5 ->03FBA39E/3C7 ->061C072D', closed=True, limit='Same completed unmutated registered phase and correct workIndex'),
            dict(edge='fill/snapshot independently sampled updatebank -> same actual header', id='B1', closed=False,
                 source='061C06EC/064C2C30/0036E4DF against seven concrete flips; lifecycle and provider tasks excluded')])
    result['counts'] = dict(functions=len(records), spans=len(sites), source_hashes=len(sources), missing_sources=len(missing),
        descriptor_rip_references=len(descriptor_refs), prefix_address_references=len(prefix_refs),
        literal_displacement_references=len(disp_refs), joined_context_displacement_references=sum(r['context_identity_joined'] for r in disp_refs),
        bank_rip_references=len(bank_refs), bank_direct_writes=len(bank_writes), payload_helper_calls=len(helper_calls),
        contracts=counts['contracts.tsv'], aliases=counts['names.tsv'])
    (HERE/'evidence.json').write_text(json.dumps(result, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(result['counts'], indent=2))
    print('Original extraction passed; M1 selected membership/active invariant and B1 bank interval remain false.')

def main():
    p = argparse.ArgumentParser()
    p.add_argument('--inspect', nargs='+')
    p.add_argument('--refs', nargs=2)
    p.add_argument('--callers')
    args = p.parse_args()
    a = Analysis()
    if args.inspect:
        for s in args.inspect:
            va = int(s, 16)
            print(json.dumps(a.span(va, 12, 24), indent=2))
        return
    if args.refs:
        print(json.dumps(a.refs(*(int(s, 16) for s in args.refs)), indent=2))
        return
    if args.callers:
        print(json.dumps(a.callers(int(args.callers, 16)), indent=2))
        return
    collect(a)

if __name__ == '__main__':
    main()
