"""Census of hardcoded PS5 retail 1.0 ELF addresses in the repo (input for `elfmap carry --keys`).

Scans installers, crates, witness JSON, cdb profiles, boot/census/kyty tools and census TSVs for
address literals, interprets each as an ELF VA (or a PE RVA when written `retail+0x...` / on a line
that names an RVA), and keeps only values that are plausible in the 1.0 ELF: instruction boundaries
inside a scanned function, function starts, PLT/GOT slots, or mapped data/bss cells.

usage: py -3.12 -I tools/port/census_hardcoded.py --repo D:/SkylineVice-wt/r73-port \
         --map target/wk-r73-port/map/<sha>.funcs.tsv --elf _decomp/ps5-retail/eboot.elf \
         --out target/wk-r73-port/census
writes <out>/census-sites.tsv (every occurrence) and <out>/census-keys.tsv (unique keys, for carry).
"""
import argparse
import bisect
import re
import struct
import sys
from collections import defaultdict
from pathlib import Path

try:
    import capstone
except ImportError:  # pragma: no cover
    capstone = None

PE_BIAS = 0x10000
GLOBS = [
    'tools/title-startup/installers/**/*.py',
    'crates/**/*.rs',
    'tools/boot/*.json',
    'tools/boot/*.cdb',
    'tools/boot/**/*.cdb',
    'tools/boot/*.py',
    'tools/census/*.py',
    'tools/census/**/*.tsv',
    'tools/kyty/*.py',
    'tools/kyty/**/*.json',
    'tools/kyty/**/*.tsv',
    'evidence/*.tsv',
]
RE_PE = re.compile(r'retail\s*\+\s*0x([0-9A-Fa-f_]{4,10})')
RE_HEX = re.compile(r'(?<![0-9A-Za-z_])0x([0-9A-Fa-f][0-9A-Fa-f_]{5,10})(?![0-9A-Za-z_])')
RE_BARE = re.compile(r'(?<![0-9A-Za-z_+])([0-9A-Fa-f]{8})(?![0-9A-Za-z_])')
RVA_LINE = re.compile(r'\b(rva|RVA|pe_rva|PE_RVA|pe\s*\+)\b')


class Elf:
    def __init__(self, path):
        self.raw = Path(path).read_bytes()
        phoff, = struct.unpack_from('<Q', self.raw, 0x20)
        phnum, = struct.unpack_from('<H', self.raw, 0x38)
        self.loads = []
        for i in range(phnum):
            t, fl, off, va, _, fs, ms = struct.unpack_from('<IIQQQQQ', self.raw, phoff + i * 56)
            if t == 1 and ms:
                self.loads.append((va, off, fs, ms, fl))

    def seg(self, va):
        for s in self.loads:
            if s[0] <= va < s[0] + s[3]:
                return s
        return None

    def read(self, va, n):
        for v, o, fs, _, _ in self.loads:
            if v <= va and va + n <= v + fs:
                return self.raw[o + va - v:o + va - v + n]
        return None


def load_funcs(tsv):
    starts, sizes = [], []
    with open(tsv, encoding='utf-8') as f:
        next(f)
        for line in f:
            c = line.split('\t')
            starts.append(int(c[0], 16))
            sizes.append(int(c[1]))
    return starts, sizes


def classify(v, elf, starts, sizes, md, cache):
    s = elf.seg(v)
    if s is None:
        return 'unmapped'
    if s[4] & 1:
        i = bisect.bisect_right(starts, v) - 1
        if i < 0 or v >= starts[i] + sizes[i]:
            return 'text-nofunc'
        if starts[i] == v:
            return 'func'
        if md is None:
            return 'insn?'
        fs = starts[i]
        if fs not in cache:
            code = elf.read(fs, sizes[i]) or b''
            cache[fs] = {ins.address for ins in md.disasm(code, fs)}
        return 'insn' if v in cache[fs] else 'nonboundary'
    return 'bss' if v >= s[0] + s[2] else ('rodata' if s[4] == 4 else 'data')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('--repo', type=Path, required=True)
    ap.add_argument('--map', type=Path, required=True, help='<sha>.funcs.tsv from elfmap scan')
    ap.add_argument('--elf', type=Path, required=True)
    ap.add_argument('--out', type=Path, required=True)
    ap.add_argument('--extra', type=Path, action='append', default=[], help='extra files/dirs (TSV/JSON/cdb)')
    a = ap.parse_args()
    elf = Elf(a.elf)
    starts, sizes = load_funcs(a.map)
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64) if capstone else None
    if md is not None:
        md.skipdata = True  # keep sweeping past bytes capstone cannot decode (new ISA, data)
    cache = {}
    files = set()
    for g in GLOBS:
        files.update(p for p in a.repo.glob(g) if p.is_file())
    for e in a.extra:
        files.update([e] if e.is_file() else [p for p in e.rglob('*') if p.suffix in ('.tsv', '.json', '.cdb', '.py', '.rs')])
    rows = []
    keep = {'func', 'insn', 'nonboundary', 'data', 'rodata', 'bss'}
    for p in sorted(files):
        if 'port' in p.parts and p.parts[-2] == 'port':
            continue
        try:
            text = p.read_text(encoding='utf-8', errors='replace')
        except OSError:
            continue
        rel = p.relative_to(a.repo).as_posix() if p.is_relative_to(a.repo) else p.as_posix()
        bare_ok = p.suffix in ('.tsv', '.json', '.cdb') or p.suffix in ('.rs', '.py')
        for ln, line in enumerate(text.splitlines(), 1):
            seen = set()
            for m in RE_PE.finditer(line):
                v = int(m.group(1).replace('_', ''), 16) - PE_BIAS
                seen.add(m.start(1))
                rows.append((v, 'pe', rel, ln, m.group(0)))
            pe_line = bool(RVA_LINE.search(line))
            for m in RE_HEX.finditer(line):
                if m.start(1) in seen:
                    continue
                raw = m.group(1).replace('_', '')
                if len(raw) < 6 or len(raw) > 9:
                    continue
                v = int(raw, 16)
                rows.append((v - PE_BIAS if pe_line else v, 'pe?' if pe_line else 'elf', rel, ln, m.group(0)))
            if bare_ok:
                for m in RE_BARE.finditer(line):
                    tok = m.group(1)
                    if line[max(0, m.start(1) - 2):m.start(1)].lower() == '0x' or tok.isalpha():
                        continue
                    rows.append((int(tok, 16), 'elf-bare', rel, ln, tok))
    out = []
    for v, interp, rel, ln, lit in rows:
        if v < 0x1000:
            continue
        cls = classify(v, elf, starts, sizes, md, cache)
        out.append((v, cls, interp, rel, ln, lit))
    a.out.mkdir(parents=True, exist_ok=True)
    with (a.out / 'census-sites.tsv').open('w', encoding='utf-8', newline='\n') as f:
        print('key\tclass\tinterp\tfile\tline\tliteral', file=f)
        for v, cls, interp, rel, ln, lit in sorted(out, key=lambda r: (r[3], r[4], r[0])):
            print(f'{v:08X}\t{cls}\t{interp}\t{rel}\t{ln}\t{lit}', file=f)
    keys = defaultdict(set)
    for v, cls, interp, rel, ln, lit in out:
        if cls in keep and not (interp == 'elf-bare' and cls in ('data', 'rodata', 'bss') and not rel.endswith(('.json', '.tsv', '.cdb'))):
            keys[v].add(rel)
    with (a.out / 'census-keys.tsv').open('w', encoding='utf-8', newline='\n') as f:
        print('key\tsources', file=f)
        for v in sorted(keys):
            print(f'{v:08X}\t{",".join(sorted(keys[v])[:3])}{"…" if len(keys[v]) > 3 else ""}', file=f)
    by = defaultdict(int)
    for r in out:
        by[r[1]] += 1
    print(f'files {len(files)} occurrences {len(out)} by class {dict(by)} -> unique keys kept {len(keys)}')
    files_by = defaultdict(int)
    for v, cls, interp, rel, ln, lit in out:
        if cls in keep:
            files_by[rel.split('/')[0] + '/' + (rel.split('/')[1] if '/' in rel else '')] += 1
    print('kept occurrences by area:', dict(sorted(files_by.items(), key=lambda kv: -kv[1])[:12]))
    return 0


if __name__ == '__main__':
    sys.exit(main())
