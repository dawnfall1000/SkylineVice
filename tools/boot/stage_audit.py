"""Offline stage audit: re-run the arena attach under a tracer of app_retarget, then check every
retarget row against the stock ELF bytes and the staged PE bytes. Never executes a PE.

usage: py -3.12 -B stage_audit.py <staged.exe> <label> [armed|default] [--stock-pe P] [--elf P] [--out DIR]
Run with the repo's tools/title-startup on the import path (the script adds it itself).
Writes <out>/<label>-app-windows.tsv and <label>-owners.tsv; exits 1 on any mismatch.
"""
from collections import Counter
from itertools import combinations
import argparse
import hashlib
import mmap
from pathlib import Path
import struct
import sys

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / 'tools' / 'title-startup'))
from installers.symbols import select_cli  # noqa: E402
if __name__ == '__main__':
    select_cli()
from installers.abi import attach_ps5_arena as arena  # noqa: E402

MAIN = Path('D:/SkylineVice')


def sections(pe):
    p, = struct.unpack_from('<I', pe, 60)
    n, = struct.unpack_from('<H', pe, p + 6)
    opt, = struct.unpack_from('<H', pe, p + 20)
    return {name.rstrip(b'\0').decode(): (virt, va, raw_size, off) for name, virt, va, raw_size, off in
            (struct.unpack_from('<8sIIII', pe, p + 24 + opt + 40 * i) for i in range(n))}


def read_rva(pe, rva, size):
    for _, va, raw_size, off in sections(pe).values():
        if va <= rva and rva + size <= va + raw_size:
            return bytes(pe[off + rva - va:off + rva - va + size])
    raise AssertionError(f'not file-backed: {rva:08X}+{size}')


def elf_reader(path):
    raw = path.read_bytes()
    phoff, = struct.unpack_from('<Q', raw, 0x20)
    phentsize, phnum = struct.unpack_from('<HH', raw, 0x36)
    loads = []
    for i in range(phnum):
        p_type, _, p_offset, p_vaddr, _, p_filesz = struct.unpack_from('<IIQQQQ', raw, phoff + i * phentsize)
        if p_type == 1 and p_filesz:
            loads.append((p_vaddr, p_offset, p_filesz))

    def read(va, n):
        for vaddr, off, size in loads:
            if vaddr <= va and va + n <= vaddr + size:
                return raw[off + va - vaddr: off + va - vaddr + n]
        return None
    return read


def iter_frames(f):
    while f is not None:
        yield f
        f = f.f_back


def owner(f):
    while f.f_code.co_name in {'retarget', 'retarget_reader', 'retarget_load'}:
        f = f.f_back
    if f.f_code.co_name == '<lambda>':
        for parent in iter_frames(f.f_back):
            if parent.f_code.co_name.startswith('install_'):
                return parent.f_code.co_name
        return Path(f.f_code.co_filename).stem + ':lambda'
    return f.f_code.co_name


def trace(stock_pe, staged, **kwargs):
    rows = []

    def profile(frame, event, _):
        if event == 'call' and frame.f_code.co_name == 'app_retarget':
            a = frame.f_locals
            rows.append((a['site'], bytes.fromhex(a['original']), a['target'], a['opcode'], owner(frame.f_back)))

    data = bytearray(stock_pe.read_bytes())
    try:
        sys.setprofile(profile)
        image = arena.attach(data, **kwargs)
    finally:
        sys.setprofile(None)
    assert image is data
    with staged.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as mm:
        assert len(mm) == len(image) and mm[:] == image, f'{staged} is not the exact attach reconstruction'
    print(staged.name, 'exact reconstruction', hashlib.sha256(image).hexdigest())
    return image, rows


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('staged', type=Path)
    ap.add_argument('label')
    ap.add_argument('mode', nargs='?', default='armed', choices=['armed', 'default'])
    ap.add_argument('--symbols', type=Path, help='resolved ELF symbols (default: retail 1.0 carrier)')
    ap.add_argument('--symbols-dir', type=Path, help='search this directory for <eboot SHA-256>.tsv')
    ap.add_argument('--stock-pe', type=Path, default=MAIN / 'target/ps5-boot-current/retail.exe')
    ap.add_argument('--stock-pe-sha256', default=arena.EXPECTED_PE, help='verified stock conversion digest')
    ap.add_argument('--elf', type=Path, default=MAIN / '_decomp/ps5-retail/eboot.elf')
    ap.add_argument('--out', type=Path, default=None, help='default: directory of the staged exe')
    a = ap.parse_args()
    out = a.out or a.staged.resolve().parent
    out.mkdir(parents=True, exist_ok=True)
    armed = a.mode == 'armed'
    image, rows = trace(a.stock_pe, a.staged, arm_c11_aliases=armed, arm_p2_c11_cont=armed, arm_input=armed,
                        stock_pe_sha256=a.stock_pe_sha256.lower())
    with (out / f'{a.label}-app-windows.tsv').open('w', encoding='utf-8') as f:
        print('pe_rva\tbytes\tstock\ttarget\topcode\tcaller', file=f)
        for site, raw, target, op, own in sorted(rows):
            print(f'{site:08X}\t{len(raw)}\t{raw.hex()}\t{target:08X}\t{op.hex()}\t{own}', file=f)
    owners = Counter(r[4] for r in rows)
    with (out / f'{a.label}-owners.tsv').open('w', encoding='utf-8') as f:
        print('owner\trows', file=f)
        for name, n in sorted(owners.items(), key=lambda kv: (-kv[1], kv[0])):
            print(f'{name}\t{n}', file=f)
    print('owners:', len(owners), dict(owners.most_common(8)), '...')

    elf = elf_reader(a.elf)
    ov = Counter((x, y) for x, y in combinations(sorted((s, s + len(r)) for s, r, *_ in rows), 2) if x[1] > y[0])
    overlapped = {s for pair in ov for s, _ in pair}
    elf_bad, elf_unmapped, pe_bad, chained = [], 0, [], []
    for site, raw, target, op, own in rows:
        e = elf(site - 0x10000, len(raw))
        if e is None:
            elf_unmapped += 1
        elif e != raw:
            first = [r for r in rows if r[0] == site and r[4] != own]
            if site in overlapped and any(elf(site - 0x10000, len(r[1])) == r[1] for r in first):
                chained.append((hex(site), own))
            else:
                elf_bad.append((hex(site), own))
    print('overlap-chain retargets (expected bytes = earlier retarget):', chained)
    for site, raw, target, op, own in rows:
        if site in overlapped:
            continue
        expected = (op + struct.pack('<i', target - site - 5)).ljust(len(raw), b'\x90')
        if read_rva(image, site, len(raw)) != expected:
            pe_bad.append((hex(site), own))
    print(f'retarget rows {len(rows)}; ELF stock-byte mismatches {len(elf_bad)} {elf_bad[:5]}; '
          f'unmapped in ELF {elf_unmapped}; staged-PE patch mismatches (non-overlapping) {len(pe_bad)} {pe_bad[:5]}')
    print('window overlaps:', sorted((f'{x[0]:08X}', f'{y[0]:08X}') for x, y in ov))
    sys.exit(1 if elf_bad or pe_bad else 0)


if __name__ == '__main__':
    main()
