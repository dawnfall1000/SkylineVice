"""r37-d1: per open g3 row, inspect the current stage (site, sink, path ancestors)."""
import sys, json, csv, re, os
from pathlib import Path
sys.path.insert(0, r'D:/SkylineVice-wt/r37-d1/tools/title-startup')
import census_join as cj
import capstone as cs
from capstone import x86_const as x86

OUT = Path(r'D:/SkylineVice/target/wk-r37-d1')
old = cj.Pe(Path(r'D:/SkylineVice/target/ps5-boot-current/retail.exe').read_bytes())
new = cj.Pe((OUT / 'stage.bin').read_bytes())
st = cj.Stage.__new__(cj.Stage)
st.old, st.new = old, new
st.md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64); st.md.detail = True; st.thunks = {}
W = sorted(tuple(w) for w in json.load(open(OUT / 'windows.json')))


def wins(a, n=5):
    return [w for w in W if w[0] < a + n and w[1] > a]


def desc(elf):
    a = elf + cj.BIAS
    if old.read(a, 5) == new.read(a, 5):
        return None
    ins = st.instruction(a)
    if ins is None:
        return {'ins': 'undecodable'}
    d = {'ins': f'{ins.mnemonic} {ins.op_str}', 'old': old.read(a, 5).hex(), 'new': new.read(a, 5).hex()}
    if ins.mnemonic in ('jmp', 'call') and ins.operands and ins.operands[0].type == x86.X86_OP_IMM:
        b, t, e, bd = st.thunk(ins.operands[0].imm)
        d.update(bridges=b, traps=len(t), exits=[f'{x - cj.BIAS:08X}' for x in e][:8], unbounded=bd)
    return d


rows = list(csv.DictReader(open(r'D:/SkylineVice/target/census/r24-gates-master.tsv', encoding='utf-8'), delimiter='\t'))
op = [r for r in rows if r['pkg'] == 'g3' and r['fix_status'].strip() not in ('closed', 'witness')]
res = []
cache = {}
def cd(v):
    if v not in cache:
        cache[v] = desc(v)
    return cache[v]
for r in op:
    site = int(re.match(r'(?:0x)?([0-9A-Fa-f]{5,8})', r['site_elf'].strip()).group(1), 16)
    m = re.search(r'path ([0-9A-F;]+)', r['stock_evidence'])
    p = m.group(1).split(';') if m else []
    m = re.match(r'\s*sink\s+([0-9A-F]{8})', r['condition'])
    sk = int(m.group(1), 16) if m else None
    # function entry of site's function (name sub_XXXX)
    fm = re.search(r'sub_([0-9A-F]{3,8})', r['function'])
    fn = int(fm.group(1), 16) if fm else None
    res.append(dict(site_elf=r['site_elf'], site=cd(site), sink=f'{sk:08X}' if sk else None,
                    sinkd=cd(sk) if sk else None, fn=f'{fn:08X}' if fn else None, fnd=cd(fn) if fn else None,
                    path=p, anc={e: cd(int(e, 16)) for e in p[:-1] if cd(int(e, 16))}))
json.dump(res, open(OUT / 'rows.json', 'w'), indent=0)
print(len(res))
