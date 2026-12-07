"""r50-r1: byte verifier for the water CPU-view windows (op 4) in a staged PE (no execution).

Usage: py -3.12 r50_r1_bytecheck.py <stock_pe> <staged_pe>

For every CPU_VIEWS site of attach_ps5_row181_river.py: the stock PE holds the expected stock
bytes, the staged PE holds `jmp rel32` into the appended fragment, the thunk decodes, sets
RDX/RCX from the listed registers, passes ESI=4, calls through the export IAT, and both exits
jump back to site+len (stock replay and handled resume). Also checks that the grid memset block
(0386F6CF..0386F845) and every anchor stay stock in the staged PE.
"""
import struct
import sys
from pathlib import Path

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools/title-startup'))
from installers.sched.attach_ps5_row181_river import ANCHORS, CPU_VIEWS  # noqa: E402

SHIFT = 0x10000


def sections(pe):
    nt, = struct.unpack_from('<I', pe, 0x3c)
    count, = struct.unpack_from('<H', pe, nt + 6)
    opt, = struct.unpack_from('<H', pe, nt + 20)
    out = []
    for i in range(count):
        s = nt + 24 + opt + i * 40
        vsize, va, rsize, raw = struct.unpack_from('<IIII', pe, s + 8)
        out.append((va, max(vsize, rsize), raw, rsize))
    return out


def reader(pe):
    secs = sections(pe)

    def rd(rva, n):
        for va, size, raw, rsize in secs:
            if va <= rva and rva + n <= va + size:
                off = rva - va
                return bytes(pe[raw + off:raw + off + n]) if off + n <= rsize else None
        return None
    return rd


stock = Path(sys.argv[1]).read_bytes()
staged = Path(sys.argv[2]).read_bytes()
rs, rt = reader(stock), reader(staged)
md = Cs(CS_ARCH_X86, CS_MODE_64)
fail = 0


def bad(msg):
    global fail
    fail += 1
    print('FAIL', msg)


for site, h in ANCHORS.items():
    want = bytes.fromhex(h)
    if rs(site + SHIFT, len(want)) != want or rt(site + SHIFT, len(want)) != want:
        bad(f'anchor {site:08X}')
block = rs(0x386F6CF + SHIFT, 0x386F845 - 0x386F6CF)
if rt(0x386F6CF + SHIFT, len(block)) != block:
    bad('memset block 0386F6CF..0386F845 patched')
for site, h, setup in CPU_VIEWS:
    want = bytes.fromhex(h)
    rva = site + SHIFT
    if rs(rva, len(want)) != want:
        bad(f'{site:08X} stock bytes differ')
        continue
    got = rt(rva, len(want))
    if got[0] != 0xE9:
        bad(f'{site:08X} not retargeted')
        continue
    thunk = rva + 5 + struct.unpack_from('<i', got, 1)[0]
    code = rt(thunk, 0x400)
    if code is None:
        bad(f'{site:08X} thunk {thunk:#x} unreadable')
        continue
    ins = list(md.disasm(code, thunk))
    text = [(i.address, i.mnemonic, i.op_str, bytes(i.bytes)) for i in ins]
    blob = b''.join(i.bytes for i in ins)
    if bytes.fromhex(setup) not in blob:
        bad(f'{site:08X} setup bytes missing')
    if b'\xbe\x04\x00\x00\x00' not in blob:
        bad(f'{site:08X} op 4 missing')
    back = rva + len(want)
    jmps = [a for a, m, o, b in text if m == 'jmp' and o.startswith('0x') and int(o, 16) == back]
    calls = [o for a, m, o, b in text if m == 'call' and 'rip' in o]
    if len(jmps) < 2:
        bad(f'{site:08X} expected stock and handled exits to {back:#x}, got {len(jmps)}')
    if not calls:
        bad(f'{site:08X} no IAT call')
    if want not in blob:
        bad(f'{site:08X} stock replay bytes missing')
    if fail == 0:
        print(f'ok {site:08X} -> thunk {thunk:#x} exits={len(jmps)}')
print('PASS' if fail == 0 else f'{fail} failures')
sys.exit(1 if fail else 0)
