"""r51-s3: intra-function CFG reachability with cut points (no target execution).
Usage: r51_s3_cfg.py ENTRY CUT[,CUT..] TARGET[,TARGET..] [limit_hex]
Follows jcc/jmp/fallthrough; calls fall through; ret/ud2/int3 end; indirect jmp reported."""
import sys
sys.path.insert(0, "D:/SkylineVice-wt/r51-s3/tools/census")
from r51_s3_dis import *
from capstone.x86 import X86_OP_IMM
cs.detail = True
def reach(entry, cuts, limit=0x8000):
    seen, work, ind = set(), [entry], []
    lo, hi = entry - 0x4000, entry + limit
    while work:
        a = work.pop()
        while a not in seen and a not in cuts:
            if not (lo <= a < hi): break
            seen.add(a)
            ins = next(cs.disasm(read(a, 16), a), None)
            if ins is None: break
            mn = ins.mnemonic
            if mn in ("ret", "ud2", "int3", "hlt"): break
            if mn == "jmp":
                if ins.operands[0].type == X86_OP_IMM: a = ins.operands[0].imm; continue
                ind.append(a); break
            if mn.startswith("j") and ins.operands[0].type == X86_OP_IMM:
                work.append(ins.operands[0].imm)
            elif mn.startswith("j"): ind.append(a)
            a += ins.size
    return seen, ind
if __name__ == "__main__":
    e = int(sys.argv[1], 16); cuts = {int(x, 16) for x in sys.argv[2].split(",") if x}
    tg = [int(x, 16) for x in sys.argv[3].split(",")]
    seen, ind = reach(e, cuts, int(sys.argv[4], 16) if len(sys.argv) > 4 else 0x8000)
    print("reached insns", len(seen), "indirect jmps", [hex(x) for x in ind])
    for t in tg: print(f"{t:08X}", "REACHED" if t in seen else "not reached")
