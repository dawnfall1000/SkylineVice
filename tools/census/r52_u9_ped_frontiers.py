"""r52-u9: classify the indirect frontiers of the PED (05B98F70) static walk.

Input: r36_c1_row181_walk.py TSV (R36_DEPTH=14, root 05B98F70). Output: TSV with, per
frontier, the receiver family derived by looking back <=12 linear instructions:
  global:<va>   receiver loaded from a rip-relative global (singleton / allocator)
  vtable:<N>    call [reg+N]
  funcptr-global call [rip+X] (import GOT / PLT slot or callback global)
  arg/unknown   receiver comes from an argument or heap object
Usage: py -3.12 -I r52_u9_ped_frontiers.py walk.tsv out.tsv
"""
import csv
import mmap
import re
import struct
import sys
from collections import Counter

from capstone import CS_ARCH_X86, CS_MODE_64, Cs

f = open('D:/SkylineVice/_decomp/ps5-retail/eboot.elf', 'rb')
elf = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
o, e, n = struct.unpack_from('<Q14xHH', elf, 32)
segs = [struct.unpack_from('<II6Q', elf, o + i * e) for i in range(n)]
md = Cs(CS_ARCH_X86, CS_MODE_64)


def rd(va, size):
    for k, _, off, base, _, length, *_ in segs:
        if k == 1 and base <= va < base + length:
            size = min(size, base + length - va)
            return bytes(elf[off + va - base:off + va - base + size])
    return b''


def back(ip):
    for start in range(ip - 60, ip - 8):
        ins = list(md.disasm(rd(start, ip - start + 16), start))
        addrs = [i.address for i in ins]
        if ip in addrs:
            return ins[max(0, addrs.index(ip) - 12):addrs.index(ip) + 1]
    return []


rows = [r for r in csv.reader(open(sys.argv[1], encoding='utf-8'), delimiter='\t')][1:]
out = []
for r in rows:
    if r[4] != 'frontier':
        continue
    ins = back(int(r[1], 16))
    last = ins[-1].op_str if ins else r[5]
    glob = None
    for i in ins[:-1]:
        m = re.search(r'rip \+ (0x[0-9a-f]+)\]', i.op_str)
        if m and i.mnemonic in ('mov', 'lea'):
            glob = i.address + i.size + int(m.group(1), 16)
    if r[5].startswith('qword ptr [rip'):
        m = re.search(r'rip \+ (0x[0-9a-f]+)\]', r[5])
        fam = f'funcptr-global:{int(r[1], 16) + 6 + int(m.group(1), 16):08X}'
    elif glob:
        fam = f'global:{glob:08X}'
    elif r[5].startswith('qword ptr [r'):
        fam = 'vtable-or-field:' + re.sub(r'.*\[(\w+).*', r'\1', r[5])
    else:
        fam = 'register:' + r[5]
    out.append((r[0], r[1], r[2], r[5], fam))
with open(sys.argv[2], 'w', newline='', encoding='utf-8') as fo:
    w = csv.writer(fo, delimiter='\t', lineterminator='\n')
    w.writerow(['function', 'site', 'kind', 'operand', 'family'])
    w.writerows(out)
c = Counter(x[4].split(':')[0] for x in out)
print(len(out), c)
g = Counter(x[4] for x in out if x[4].startswith(('global', 'funcptr')))
for k, v in g.most_common(40):
    print(v, k)
