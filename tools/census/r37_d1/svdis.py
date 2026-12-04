"""dis.py START END [new] : disassemble stock (or stage) ELF VA range, marking patched bytes."""
import sys, re
from pathlib import Path
sys.path.insert(0, r'D:/SkylineVice-wt/r37-d1/tools/title-startup')
import census_join as cj
import capstone as cs
OUT = Path(r'D:/SkylineVice/target/wk-r37-d1')
old = cj.Pe(Path(r'D:/SkylineVice/target/ps5-boot-current/retail.exe').read_bytes())
new = cj.Pe((OUT / 'stage.bin').read_bytes())
names = {}
for line in Path(r'D:/SkylineVice-wt/r37-d1/IDA-Names-PS5-Retail.md').read_text(encoding='utf-8', errors='replace').splitlines():
    m = re.match(r'0x([0-9A-Fa-f]{8})\s+(\S+)', line.strip())
    if m:
        names.setdefault(int(m.group(1), 16), m.group(2))
md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
s, e = int(sys.argv[1], 16), int(sys.argv[2], 16)
pe = new if len(sys.argv) > 3 and sys.argv[3] == 'new' else old
buf = pe.read(s + cj.BIAS, e - s)
for i in md.disasm(buf, s):
    mark = '*' if old.read(i.address + cj.BIAS, i.size) != new.read(i.address + cj.BIAS, i.size) else ' '
    extra = ''
    m = re.match(r'0x([0-9a-f]+)$', i.op_str)
    if m and i.mnemonic in ('call', 'jmp'):
        t = int(m.group(1), 16)
        extra = names.get(t, '')
    if 'rip' in i.op_str:
        m = re.search(r'rip ([+-]) 0x([0-9a-f]+)', i.op_str)
        if m:
            t = i.address + i.size + (int(m.group(2), 16) * (1 if m.group(1) == '+' else -1))
            extra = f'[{t:08X}] {names.get(t, "")}'
    print(f'{mark}{i.address:08X}: {i.mnemonic} {i.op_str}  {extra}')
