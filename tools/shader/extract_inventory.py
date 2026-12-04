"""Extract the r30-w4 inventory programs from the local retail FXDB into target/shader-cache/in/.

Reads the r30-w4 inventory TSV (target/census/r30-shader-programs-w4.tsv) and the local `shaders.rpf`, writes one
`<family>-<ordinal>-<key>.sga` blob (the raw `sgaProg` container) per unique (family, key) and `manifest.tsv`.
Output lives under the gitignored `target/` and must never be committed. Original bytes are only read and copied
locally. Python: run with `py -3.12 -B`.

  py -3.12 -B tools/shader/extract_inventory.py G:/GTAVIPS5/shaders.rpf [--inventory TSV] [--out DIR]
"""

import argparse
import csv
import mmap
import struct
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'census'))
from r30_w4_programs import Cursor  # noqa: E402  (same FXDB cursor as the census)

ARCHIVE_OFFSETS = (0x40000, 0xe980000)


def stage_tables(data, offset):
    """Return the six per-family stage lists [(name, key, start, end)] of the SGD5 block at `offset`."""
    r = Cursor(data, offset)
    if r.get(4) != b'SGD5':
        raise ValueError(f'no SGD5 block at {offset:#x}')
    r.get(8)
    for _ in range(r.u32()):
        r.sized()
    r.sized()
    stages = []
    for _ in range(6):
        family = []
        for _ in range(r.u32()):
            name = r.name()
            r.get(1)
            n = r.u32()
            start = r.at
            r.at += n
            end = r.at
            key = struct.unpack('<Q', r.get(8))[0]
            r.get(0x90)
            r.sized()
            family.append((name, key, start, end))
        stages.append(family)
    return stages


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('archive', type=Path)
    ap.add_argument('--inventory', type=Path, default=Path('target/census/r30-shader-programs-w4.tsv'))
    ap.add_argument('--out', type=Path, default=Path('target/shader-cache/in'))
    args = ap.parse_args()

    with args.inventory.open(encoding='utf-8') as f:
        rows = list(csv.DictReader(f, delimiter='\t'))
    wanted = {}
    for row in rows:
        wanted.setdefault((int(row['family']), row['key']), row)

    args.out.mkdir(parents=True, exist_ok=True)
    found = {}
    with args.archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        for off in ARCHIVE_OFFSETS:
            for family, table in enumerate(stage_tables(data, off)):
                for name, key, start, end in table:
                    k = (family, f'{key:016x}')
                    if k in wanted and k not in found:
                        blob = args.out / f'{family}-{wanted[k]["ordinal"]}-{k[1]}.sga'
                        blob.write_bytes(data[start:end])
                        found[k] = (blob.name, off)
    fields = ['key', 'family', 'ordinal', 'program', 'effect', 'code_len', 'code_fnv', 'archive_offset', 'blob']
    with (args.out / 'manifest.tsv').open('w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(fields)
        for k, row in wanted.items():
            if k in found:
                w.writerow([k[1], k[0], row['ordinal'], row['program'], row['effect'], row['code_len'],
                            row['code_fnv'], hex(found[k][1]), found[k][0]])
    missing = [k for k in wanted if k not in found]
    print(f'{len(rows)} inventory links, {len(wanted)} unique (family,key), {len(found)} extracted, '
          f'{len(missing)} missing')
    if missing:
        print('missing:', missing[:10])
        sys.exit(1)


if __name__ == '__main__':
    main()
