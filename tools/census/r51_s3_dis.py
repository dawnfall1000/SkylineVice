"""r51-s3: ELF disassembly window helper (no target execution). Usage: r51_s3_dis.py VA [count] [back]"""
import mmap, sys
from struct import unpack_from
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
ELF = "D:/SkylineVice/_decomp/ps5-retail/eboot.elf"
f = open(ELF, "rb"); m = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
phoff, = unpack_from("<Q", m, 32); es, n = unpack_from("<HH", m, 54)
LOADS = [(va, va+fs, off) for t, fl, off, va, _, fs, _, _ in (unpack_from("<II6Q", m, phoff+i*es) for i in range(n)) if t == 1]
cs = Cs(CS_ARCH_X86, CS_MODE_64)
def read(va, ln):
    for s, e, off in LOADS:
        if s <= va < e: return m[off+va-s: off+va-s+min(ln, e-va)]
    raise ValueError(hex(va))
def dis(va, ln):
    return list(cs.disasm(read(va, ln), va))
if __name__ == "__main__":
    va = int(sys.argv[1], 16); cnt = int(sys.argv[2]) if len(sys.argv) > 2 else 40
    for i in dis(va, cnt*8)[:cnt]:
        print(f"{i.address:08X} {i.mnemonic} {i.op_str}")
