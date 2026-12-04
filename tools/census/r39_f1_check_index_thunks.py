"""r39-f1 offline byte check: assemble row 181 index thunks against stock PE bytes, disassemble."""
import sys
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'title-startup'))
import capstone as cs, pefile
from installers.sched import attach_ps5_row181_indices as m
pe = pefile.PE('D:/SkylineVice/target/ps5-boot-current/retail.exe', fast_load=True)
img = pe.get_memory_mapped_image()
def read_bytes(rva, n): return img[rva:rva+n]
SCENE_RVA = 0x20000000
IAT = {s: 0x30000000 + 8*i for i, s in enumerate(m.EXPORTS)}
code = bytearray(); patches = []
m.install_row181_indices(code, SCENE_RVA, lambda s: IAT[s], lambda *p: patches.append(p), read_bytes)
print('patches', [(hex(p[0]), p[1], hex(p[2])) for p in patches], 'code', len(code))
md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
names = {v: k.decode() for k, v in IAT.items()}
start = patches[0][2] - SCENE_RVA; end = patches[1][2] - SCENE_RVA
for i in md.disasm(bytes(code[start:end]), patches[0][2]):
    extra = ''
    if i.mnemonic == 'call' and 'rip' in i.op_str:
        t = i.address + i.size + int(i.op_str.split('+ ')[1].rstrip(']'), 16); extra = names.get(t, hex(t))
    print(f'{i.address:08X} {i.mnemonic} {i.op_str} {extra}')
