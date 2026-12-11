"""Static publication audit; no imports/build/test/title/IDA execution.

Run from this worktree:
  python docs/engine/native-world-list-contract/audit.py --source-root D:/SkylineVice
Writes derived contract.tsv, names-queue.tsv, verification.json next to this file.
This verifies data identity and quoted claims, not native execution or complete reachability.
"""
from pathlib import Path
import argparse
import csv
import hashlib
import io
import json
import mmap
import struct
import subprocess

HERE = Path(__file__).resolve().parent
SCHEMA = 'func end name module layer operation engine_inputs console_outputs callers_up engine_producer coverage_today native_plan confidence evidence'.split()
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'

def read_tsv(name):
    with (HERE / name).open(encoding='utf-8-sig', newline='') as f:
        data = list(csv.reader(f, delimiter='\t'))
    assert data and all(len(r) == len(data[0]) for r in data[1:]), name
    return data[0], data[1:]

def emit_tsv(name, header, rows):
    with (HERE / name).open('w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(header)
        w.writerows(rows)

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--source-root', type=Path, required=True)
    args = ap.parse_args()
    root = args.source_root
    counts = {}
    joined = []
    for name in ['lists.tsv', 'proxies.tsv', 'techniques.tsv']:
        header, rows = read_tsv(name)
        assert header == SCHEMA, (name, header)
        assert len({r[0] for r in rows}) == len(rows), name
        for row in rows:
            assert int(row[1], 16) > int(row[0], 16), row
            assert row[4] in {'sdk', 'ctx', 'resource', 'pass', 'frame', 'other'}, row
            joined.append(row + [name])
        counts[name] = len(rows)
    emit_tsv('contract.tsv', SCHEMA + ['source'], sorted(joined, key=lambda r: (int(r[0],16),r[-1])))
    names = {}
    for file in ['lists-names.tsv', 'proxies-names.tsv', 'techniques-names.tsv']:
        header, rows = read_tsv(file)
        assert header == ['va','name','kind','comment']
        for va, name, kind, comment in rows:
            int(va,16)
            if va not in names:
                names[va] = [va,name, 'function' if kind == 'func' else kind,comment]
            else:
                old = names[va]
                old[3] += ' | ' + (f'Alternative alias {name}: ' if old[1] != name else '') + comment
    emit_tsv('names-queue.tsv', ['va','name','kind','comment'], [names[k] for k in sorted(names,key=lambda x:int(x,16))])
    counts['names-queue.tsv'] = len(names)
    ih, ir = read_tsv('indirects.tsv')
    counts['indirects.tsv'] = len(ir)
    ph, pr = read_tsv('profile-writers.tsv')
    counts['profile-writers.tsv'] = len(pr)
    source_hashes = {}
    source_lines = {}
    checked = 0
    for row in pr:
        r = dict(zip(ph,row))
        if r['line']:
            path = root / 'target' / r['source']
            if str(path) not in source_lines:
                data = path.read_bytes()
                source_hashes[str(path)] = hashlib.sha256(data).hexdigest()
                source_lines[str(path)] = data.decode('utf-8-sig').splitlines()
            line = source_lines[str(path)][int(r['line'])-1]
            assert r['lhs'] in line and r['rhs'] in line, (r,line)
            checked += 1
    assert checked == 722 and len(pr) == 737
    assert len({r[0] for r in pr}) == 88
    # Git source pin is independent of the working documentation baseline.
    raw_e2 = subprocess.check_output(['git','show','ed3e0a2b:docs/engine/world-draw-path/E2.tsv'], text=True, encoding='utf-8')
    e2 = [r for r in csv.DictReader(io.StringIO(raw_e2), delimiter='\t') if r['slot']=='6']
    targets = {int(r['target'],16) for r in e2}
    _, proxies = read_tsv('proxies.tsv')
    assert targets == {int(r[0],16) for r in proxies}
    assert len(e2)==33 and len(targets)==26
    elf = root / '_decomp/ps5-retail/eboot.elf'
    with elf.open('rb') as f, mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as mm:
        digest = hashlib.sha256(mm).hexdigest()
        assert digest == ELF_SHA
        h = struct.unpack_from('<16sHHIQQQIHHHHHH',mm)
        segments = [struct.unpack_from('<IIQQQQQQ',mm,h[5]+i*h[9]) for i in range(h[10])]
        def off(va):
            for p in segments:
                if p[0]==1 and p[3]<=va<p[3]+p[5]: return p[2]+va-p[3]
            raise ValueError(hex(va))
        def data(va,n): return bytes(mm[off(va):off(va)+n])
        dynamic = next(p for p in segments if p[0]==2)
        tags: dict[int, int] = {}
        for i in range(dynamic[5]//16):
            tag, value = struct.unpack_from('<qQ',mm,dynamic[2]+16*i)
            if tag==0: break
            tags.setdefault(tag,value)
        reloc = {}
        for i in range(tags[8]//tags.get(9,24)):
            at, info, addend = struct.unpack_from('<QQq',mm,off(tags[7])+i*tags.get(9,24))
            if info&0xffffffff==8: reloc[at]=addend
        for r in e2: assert reloc[int(r['vtable'],16)+0x30] == int(r['target'],16),r
        assert reloc[0x0A34C8C0+0x148] == reloc[0x0A38C928+0x148] == 0x12D0
        assert data(0x12D0,1)==b'\xc3'
        # Constructor-joined follow-up facts. These address points, not nearby
        # relocation cells, are written into the actual child/config objects.
        for at, target in {
            0x0A1C60F0: 0x0673A640, 0x0A1C6100: 0x06738BD0,
            0x0A34CE68: 0x00011550, 0x0A34CEE8: 0x0617AFC0,
            0x0A2603C8+0x108: 0x07D09830,
            0x0A38AA80+0x108: 0x07D09BA0,
            0x0A38AF20+0x108: 0x00CFAB70,
            0x0A38B6A0+0x108: 0x00CFAB30,
            0x0A38B820+0x108: 0x00CFAB30,
        }.items():
            assert reloc[at] == target, (hex(at), hex(target))
        byte_claims = {
            0x0672F852:'48b80100000030000000',
            0x06738BD0:'488b461048894708c3',
            0x0673A640:'8b058e5ba105c3',
            0x0851FD64:'4181fe9a000000', 0x0851FD7B:'beff000000',
            0x044960C0:'cd41c3', 0x0851FD27:'478b2499', 0x0851FD2E:'473924b8',
            0x0851FD32:'740b', 0x0851FD3C:'41b7ff',
            0x0851FD43:'47883c13', 0x0851FD47:'410f95c7',
            0x0851FD4B:'46083c19', 0x003013B4:'450fb6fe',
            0x0648E760:'4183e008', 0x0648E764:'4183e108',
        }
        for va, b in byte_claims.items(): assert data(va,len(bytes.fromhex(b)))==bytes.fromhex(b),hex(va)
        constants = {0x9AB7570:'cdcc0cbc898808bc0000000000000000',
                     0x9AB4E10:'dedd7dbfcdcc7dbf0000000000000000',
                     0x9ABF440:'0000000000000000ff3f0000ff3f0000'}
        for va, b in constants.items(): assert data(va,16)==bytes.fromhex(b),hex(va)
    # Pin all directly referenced available pseudo-C functions and archival deserializer.
    for row in joined:
        va=row[0]; p=root/'target/pseudoc'/va[:2]/(va+'.c')
        if p.exists():source_hashes[str(p)]=hashlib.sha256(p.read_bytes()).hexdigest()
    p=root/'target/rmap/shader/dec/0851E830.c'
    if p.exists():source_hashes[str(p)]=hashlib.sha256(p.read_bytes()).hexdigest()
    report = {
        'kind':'static-contract-integrity', 'gameplay_accepted':False,
        'builds_tests_title_gpu_executed':False,
        'documentation_base':'461e7a9d52db32dce5b44a058eb4abb90e53e462',
        'integration_code':'984c0e8f78ff0eeee53e8c3c8bb4a8d0b4e19aa2',
        'decoder_reference':'ed3e0a2bb1c10ab58784cd52752619a491f90b1e',
        'elf_sha256':digest, 'counts':counts,
        'profile_pseudoc_rows_read_back':checked,
        'profile_writer_functions':len({r[0] for r in pr}),
        'e2_address_points_verified_against_elf_rela':len(e2),
        'e2_unique_targets':len(targets),
        'verified_instruction_bytes':{f'{k:08X}':v for k,v in byte_claims.items()},
        'verified_scissor_constants':{f'{k:08X}':v for k,v in constants.items()},
        'source_sha256':source_hashes,
        'limits':['No native installation/runtime proof','Nested unknowns remain in indirects.tsv',
                  'Pseudo-C writer inventory excludes unrecognized/computed aliases and missing bodies',
                  'Instruction checks do not prove all transitive semantic claims'],
    }
    (HERE/'verification.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({k:v for k,v in report.items() if k not in {'source_sha256','verified_instruction_bytes','verified_scissor_constants'}},indent=2))

if __name__=='__main__':main()
