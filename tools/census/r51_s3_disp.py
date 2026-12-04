"""r51-s3: find instructions whose memory displacement equals a given disp32 (ELF text). Usage: r51_s3_disp.py DISP_HEX [maxprint]"""
import sys, re
sys.path.insert(0, "D:/SkylineVice-wt/r51-s3/tools/census")
from r51_s3_dis import *
import struct
def scan(disp):
    pat = struct.pack("<I", disp)
    out = []
    for s, e, off in LOADS:
        d = m[off:off+(e-s)]
        i = 0
        while True:
            i = d.find(pat, i)
            if i < 0: break
            va = s + i
            # try decode starting 1..7 bytes back where instruction covers disp
            for back in range(2, 9):
                ins = list(cs.disasm(bytes(d[i-back:i-back+16]) if i-back >= 0 else b"", va-back))[:1]
                if ins and ins[0].address+ins[0].size >= va+4 and ins[0].address < va and f"{disp:#x}" in ins[0].op_str:
                    out.append(ins[0]); break
            i += 1
    return out
if __name__ == "__main__":
    for i in scan(int(sys.argv[1], 16))[: int(sys.argv[2]) if len(sys.argv) > 2 else 80]:
        print(f"{i.address:08X} {i.mnemonic} {i.op_str}")
