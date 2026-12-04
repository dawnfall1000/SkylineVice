"""r36-c1: static forward walk of scheduler row 181 against the current installer set.

GPU-free and title-free: disassembles _decomp/ps5-retail/eboot.elf (ELF VAs) and
builds the patched image in memory with census_join.Stage (attach_ps5_arena)
from target/ps5-boot-current/retail.exe to mark every walked instruction that
lies inside an installer patch window.

Walk: per function, flow-follow from the entry (jcc both arms, jmp targets,
stop at ret/ud2/int3). Direct calls and tail jumps outside the current function
become children. Indirect calls/jumps are frontiers (recorded, not followed).
Library thunks (PLT range) and functions in --stop are leaves.

Usage: py -3.12 -I tools/census/r36_c1_row181_walk.py <worktree> <out.tsv> [root ...]
"""
import csv
import struct
import sys
from collections import deque
from pathlib import Path

import capstone as cs
from capstone import x86

wt = Path(sys.argv[1])
out = Path(sys.argv[2])
roots = [int(a, 16) for a in sys.argv[3:]] or [0x069A1160]
ELF = Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
data = ELF.read_bytes()
phoff = struct.unpack_from('<Q', data, 0x20)[0]
phnum = struct.unpack_from('<H', data, 0x38)[0]
SEGS = []
for i in range(phnum):
    t, f, off, va, pa, fsz, msz, al = struct.unpack_from('<IIQQQQQQ', data, phoff + 56 * i)
    if t == 1 and f & 1:
        SEGS.append((va, off, fsz))
TEXT_END = 0x8F692DC
PLT_START = 0x8F67000  # libc/kernel import thunks (memset 08F67830 etc.)


def rd(va, n):
    for sva, off, fsz in SEGS:
        if sva <= va < sva + fsz:
            return data[off + va - sva: off + va - sva + n]
    return b''


md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
md.detail = True

sys.path.insert(0, str(wt / 'tools/title-startup'))
import census_join as cj  # noqa: E402

stage = cj.Stage(Path('D:/SkylineVice'))
windows = [(lo - cj.BIAS, hi - cj.BIAS, f, line) for lo, hi, f, line in stage.patch_windows]
windows.sort()
starts = [w[0] for w in windows]
maxw = max(hi - lo for lo, hi, _, _ in windows)
import bisect  # noqa: E402


def covering(lo, hi):
    i = bisect.bisect_right(starts, hi - 1)
    j = bisect.bisect_left(starts, lo - maxw)
    return [w for w in windows[j:i] if w[1] > lo and w[0] < hi]


def walk_function(entry, limit=40000):
    """Return (instructions, calls, tails, frontiers)."""
    seen = {}
    work = [entry]
    calls, tails, frontiers = [], [], []
    while work and len(seen) < limit:
        ip = work.pop()
        while ip not in seen:
            code = rd(ip, 16)
            ins = next(md.disasm(code, ip, 1), None)
            if ins is None:
                frontiers.append((ip, 'undecodable', ''))
                break
            seen[ip] = ins
            mn = ins.mnemonic
            nxt = ip + ins.size
            if mn in ('ret', 'retf', 'ud2', 'int3', 'hlt'):
                break
            op = ins.operands[0] if ins.operands else None
            if mn == 'call':
                if op.type == x86.X86_OP_IMM:
                    calls.append((ip, op.imm))
                else:
                    frontiers.append((ip, 'indirect-call', ins.op_str))
                ip = nxt
                continue
            if mn == 'jmp':
                if op.type == x86.X86_OP_IMM:
                    t = op.imm
                    # Tail jump heuristic: far outside and a function-looking target.
                    if abs(t - entry) > 0x8000 and (t >= PLT_START or rd(t, 1) == b'\x55' or t < entry):
                        tails.append((ip, t))
                        break
                    ip = t
                    continue
                frontiers.append((ip, 'indirect-jmp', ins.op_str))
                break
            if mn.startswith('j') or mn.startswith('loop'):
                if op.type == x86.X86_OP_IMM:
                    work.append(op.imm)
            ip = nxt
    return seen, calls, tails, frontiers


def main():
    stop = set()
    rows = []
    order = []
    queue = deque((r, None, None, 0) for r in roots)
    visited = set()
    max_depth = int(__import__('os').environ.get('R36_DEPTH', '6'))
    while queue:
        fn, parent, site, depth = queue.popleft()
        if fn in visited:
            continue
        visited.add(fn)
        order.append(fn)
        if fn >= PLT_START or fn in stop:
            rows.append((fn, parent, site, depth, 'leaf', '', '', ''))
            continue
        seen, calls, tails, fronts = walk_function(fn)
        lo, hi = min(seen), max(seen) + seen[max(seen)].size
        win = covering(lo, hi)
        hooked = sorted({f'{w[0]:08X}:{Path(w[2]).name}:{w[3]}' for w in win
                         if any(w[0] < a + seen[a].size and w[1] > a for a in seen)})
        rows.append((fn, parent, site, depth, 'fn', len(seen), ';'.join(hooked[:12]), len(fronts)))
        for ip, kind, opstr in fronts:
            w = covering(ip, ip + seen[ip].size) if ip in seen else []
            rows.append((fn, ip, kind, depth, 'frontier', opstr,
                         ';'.join(f'{x[0]:08X}:{Path(x[2]).name}:{x[3]}' for x in w), ''))
        for ip, t in calls + tails:
            w = covering(ip, ip + 5)
            rows.append((fn, ip, f'{t:08X}', depth, 'call' if (ip, t) in calls else 'tail', '',
                         ';'.join(f'{x[0]:08X}:{Path(x[2]).name}:{x[3]}' for x in w), ''))
            if depth + 1 <= max_depth and not w:
                queue.append((t, fn, ip, depth + 1))
    with open(out, 'w', newline='', encoding='utf-8') as f:
        wr = csv.writer(f, delimiter='\t', lineterminator='\n')
        wr.writerow(['function', 'site', 'target_or_kind', 'depth', 'row', 'detail', 'windows', 'frontiers'])
        for r in rows:
            wr.writerow([f'{x:08X}' if isinstance(x, int) and x > 0xFFFF else ('' if x is None else x) for x in r])
    print('functions', len(order), 'rows', len(rows), 'windows', len(windows))


main()
