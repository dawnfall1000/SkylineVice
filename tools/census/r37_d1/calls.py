"""calls.py FN [LEN]: direct calls/jmps out of a stock function body (linear sweep), with stage status of each target."""
import sys, re
from pathlib import Path
sys.path.insert(0, r'D:/SkylineVice/target/wk-r37-d1')
exec(open(r'D:/SkylineVice/target/wk-r37-d1/rest2.py').read().split('for e in sys.argv')[0])
f = int(sys.argv[1], 16)
n = int(sys.argv[2], 16) if len(sys.argv) > 2 else 0x600
a = f + cj.BIAS
print(f'{f:08X} {names.get(f, "")} entry [{desc(f)}]')
for i in st.md.disasm(old.read(a, n), a):
    if i.mnemonic == 'int3':
        break
    patched = old.read(i.address, i.size) != new.read(i.address, i.size)
    if i.mnemonic == 'call' or (i.mnemonic == 'jmp' and i.operands and i.operands[0].type == x86.X86_OP_IMM and not (a <= i.operands[0].imm < a + n)):
        if i.operands and i.operands[0].type == x86.X86_OP_IMM:
            t = i.operands[0].imm - cj.BIAS
            print(f'  {"*" if patched else " "}{i.address - cj.BIAS:08X} {i.mnemonic} {t:08X} {names.get(t, "")} [{desc(t)}]')
        else:
            print(f'  {"*" if patched else " "}{i.address - cj.BIAS:08X} {i.mnemonic} {i.op_str}')
    elif patched:
        print(f'  *{i.address - cj.BIAS:08X} {i.mnemonic} {i.op_str} (patched)')
