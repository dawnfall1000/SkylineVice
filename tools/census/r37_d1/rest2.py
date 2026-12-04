"""For undecided rows: stock instruction at site, call target + its stage status, containing fn + its stage status."""
import sys, json, re, subprocess
from pathlib import Path
sys.path.insert(0, r'D:/SkylineVice-wt/r37-d1/tools/title-startup')
import census_join as cj
import capstone as cs
from capstone import x86_const as x86
D = Path(r'D:/SkylineVice/target/wk-r37-d1')
old = cj.Pe(Path(r'D:/SkylineVice/target/ps5-boot-current/retail.exe').read_bytes())
new = cj.Pe((D / 'stage.bin').read_bytes())
st = cj.Stage.__new__(cj.Stage)
st.old, st.new = old, new
st.md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64); st.md.detail = True; st.thunks = {}
names = {}
for line in Path(r'D:/SkylineVice-wt/r37-d1/IDA-Names-PS5-Retail.md').read_text(encoding='utf-8', errors='replace').splitlines():
    m = re.match(r'0x([0-9A-Fa-f]{8})\s+(\S+)', line.strip())
    if m:
        names.setdefault(int(m.group(1), 16), m.group(2))


def desc(elf):
    a = elf + cj.BIAS
    if old.read(a, 5) == new.read(a, 5):
        return 'stock'
    ins = st.instruction(a)
    s = f'{ins.mnemonic} {ins.op_str}' if ins else '?'
    if ins and ins.mnemonic in ('jmp', 'call') and ins.operands and ins.operands[0].type == x86.X86_OP_IMM:
        b, t, e, bd = st.thunk(ins.operands[0].imm)
        s += f' bridges={b} traps={len(t)} exits={[f"{x - cj.BIAS:08X}" for x in e][:6]}'
    return s


def fstart(elf):
    a = elf + cj.BIAS
    buf = old.read(a - 0x6000, 0x6000)
    i = buf.rfind(b'\x55\x48\x89\xe5')
    return elf - 0x6000 + i if i >= 0 else None


for e in sys.argv[1:]:
    elf = int(e, 16)
    a = elf + cj.BIAS
    ins = next(st.md.disasm(old.read(a, 15), a, 1), None)
    s = f'{ins.mnemonic} {ins.op_str}' if ins else '?'
    tgt = None
    if ins and ins.operands and ins.operands[0].type == x86.X86_OP_IMM and ins.mnemonic in ('call', 'jmp'):
        tgt = ins.operands[0].imm - cj.BIAS
        s = f'{ins.mnemonic} {tgt:08X} {names.get(tgt, "")}'
    f = fstart(elf)
    print(f'{elf:08X} [{desc(elf)}] {s}' + (f' | tgt {desc(tgt)}' if tgt else '') +
          (f' | fn {f:08X} {names.get(f, "")} [{desc(f)}]' if f else ''))
