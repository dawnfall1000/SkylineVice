"""Stage status for every element of the full row-180 paths and the containing-function hook of every open row."""
import sys, json, re
from pathlib import Path
exec(open(r'D:/SkylineVice/target/wk-r37-d1/rest2.py').read().split('for e in sys.argv')[0])
R = json.load(open(D / 'rows.json'))
TREE = json.load(open(D / 'treepaths.json'))
els, tgts = set(), {}
for x in R:
    els.update(x['path'])
for v in TREE.values():
    for _, _, p in v:
        if p:
            els.update(p.split(';'))


def full(elf):
    a = elf + cj.BIAS
    if old.read(a, 5) == new.read(a, 5):
        return None
    ins = st.instruction(a)
    d = {'ins': f'{ins.mnemonic} {ins.op_str}' if ins else '?'}
    if ins and ins.mnemonic in ('jmp', 'call') and ins.operands and ins.operands[0].type == x86.X86_OP_IMM:
        b, t, e, bd = st.thunk(ins.operands[0].imm)
        d.update(bridges=b, traps=len(t), exits=[f'{q - cj.BIAS:08X}' for q in e], unbounded=bd)
    return d


anc, calls = {}, {}
for e in els:
    if len(e) != 8:
        continue
    v = int(e, 16)
    d = full(v)
    if d:
        anc[e] = d
    a = v + cj.BIAS
    i = next(st.md.disasm(old.read(a, 15), a, 1), None)
    if i and i.mnemonic in ('call', 'jmp') and i.operands and i.operands[0].type == x86.X86_OP_IMM:
        calls[e] = f'{i.operands[0].imm - cj.BIAS:08X}'
fnhook = {}
for x in R:
    s = int(x['site_elf'], 16)
    f = fstart(s)
    if f is None:
        continue
    d = full(f)
    if d and d.get('bridges'):
        fnhook[x['site_elf']] = dict(fn=f'{f:08X}', **d)
json.dump(anc, open(D / 'anc_full.json', 'w'), indent=0)
json.dump(calls, open(D / 'calltargets.json', 'w'), indent=0)
json.dump(fnhook, open(D / 'fnhook.json', 'w'), indent=0)
print(len(els), len(anc), len(calls), len(fnhook))
