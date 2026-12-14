"""Console call-site census including tail-jump wrappers.

Scans the executable PT_LOAD of the retail ELF for E8/E9 rel32 into console PLT entries
(libSceAgc, libSceAgcDriver, libSceVideoOut, libSceAmpr and the other modules listed in
target/wk-r71-kytybound/boundary.tsv), then for functions that reach a PLT entry by a tail
jump (E9 rel32 into the PLT, at any point of their body, transitively through further tail jumps) and counts the calls
to those wrappers as console call sites too. The AnyKyty live trace showed 345 live sites of
this second kind that the plain scan misses (docs/engine/boundary-coverage/live-anykyty).

Usage: py -3.12 -I console_callsites.py <out.tsv> [module-substring ...]
Output: site  kind(direct|via-wrapper)  wrapper  import  module
"""
import bisect, csv, re, struct, sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
ELF = REPO / '_decomp/ps5-retail/eboot.elf'


def load_plt(filters):
    plt = {}
    for r in csv.DictReader(open(REPO / 'target/wk-r71-kytybound/boundary.tsv', encoding='utf-8'), delimiter='\t'):
        m = re.search(r'PLT=([0-9A-Fa-f]{8})', r['note'])
        if m and (not filters or any(f in r['module'] for f in filters)):
            plt[int(m.group(1), 16)] = (r['name'], r['module'])
    return plt


def main(out, filters):
    elf = ELF.read_bytes()
    phoff, = struct.unpack_from('<Q', elf, 0x20)
    phentsize, phnum = struct.unpack_from('<HH', elf, 0x36)
    text = None
    for i in range(phnum):
        t, fl, off, va, pa, fs, ms, al = struct.unpack_from('<IIQQQQQQ', elf, phoff + i * phentsize)
        if t == 1 and fl & 1:
            text = (off, va, fs)
    off, base, size = text
    code = memoryview(elf)[off:off + size]
    plt = load_plt(filters)
    funcs = []
    for line in open(REPO / 'target/rmap/modules/dump/funcs.tsv', encoding='utf-8', errors='replace'):
        p = line.rstrip('\r\n').split('\t')
        if len(p) >= 2:
            funcs.append((int(p[0], 16), int(p[1], 16)))
    funcs.sort()
    fstarts = [f[0] for f in funcs]

    def rel_targets(opcode):
        i = 0
        while True:
            i = elf.find(bytes([opcode]), off + i, off + size - 5) - off
            if i < 0:
                return
            va = base + i
            yield va, (va + 5 + struct.unpack_from('<i', code, i + 1)[0]) & 0xFFFFFFFF
            i += 1

    direct = [(va, t) for op in (0xE8, 0xE9) for va, t in rel_targets(op) if t in plt]
    wrappers = {}
    def owner(va):
        j = bisect.bisect_right(fstarts, va) - 1
        return funcs[j][0] if j >= 0 and va < funcs[j][1] else None
    for va, t in direct:
        if code[va - base] == 0xE9 and owner(va) is not None:
            wrappers[owner(va)] = t
    jumps = [(va, t) for va, t in rel_targets(0xE9)]
    while True:
        added = 0
        for va, t in jumps:
            f = owner(va)
            if t in wrappers and f is not None and f not in wrappers and f != t:
                wrappers[f] = wrappers[t]
                added += 1
        if not added:
            break
    rows = [(va, 'direct', '', *plt[t]) for va, t in direct if code[va - base] == 0xE8 or va not in {f for f in fstarts}]
    for op in (0xE8, 0xE9):
        for va, t in rel_targets(op):
            if t in wrappers:
                rows.append((va, 'via-wrapper', f'{t:08X}', *plt[wrappers[t]]))
    rows.sort()
    with open(out, 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(['site', 'kind', 'wrapper', 'import', 'module'])
        for va, kind, wr, name, mod in rows:
            w.writerow([f'{va:08X}', kind, wr, name, mod])
    print(f'{len(plt)} PLT imports; {sum(1 for r in rows if r[1] == "direct")} direct sites; '
          f'{len(wrappers)} tail-jump wrappers; {sum(1 for r in rows if r[1] == "via-wrapper")} sites through wrappers')


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2:])
