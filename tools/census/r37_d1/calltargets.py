"""Stock call/jmp targets for every path element (ELF VA) of the open g3 rows."""
import sys, json, re
from pathlib import Path
sys.path.insert(0, r'D:/SkylineVice-wt/r37-d1/tools/title-startup')
import census_join as cj
import capstone as cs
from capstone import x86_const as x86
D = Path(r'D:/SkylineVice/target/wk-r37-d1')
old = cj.Pe(Path(r'D:/SkylineVice/target/ps5-boot-current/retail.exe').read_bytes())
md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64); md.detail = True
R = json.load(open(D / 'rows.json'))
els = sorted({e for x in R for e in x['path'] if len(e) == 8})
out = {}
for e in els:
    a = int(e, 16) + cj.BIAS
    i = next(md.disasm(old.read(a, 15), a, 1), None)
    if i and i.mnemonic in ('call', 'jmp') and i.operands and i.operands[0].type == x86.X86_OP_IMM:
        out[e] = f'{i.operands[0].imm - cj.BIAS:08X}'
json.dump(out, open(D / 'calltargets.json', 'w'), indent=0)
print(len(els), len(out))
