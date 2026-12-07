"""r39-f1: write an extract_inventory.py inventory for every deferred_tiled pass of the local FXDB.

  py -3.12 -I tools/census/r39_f1_deferred_tiled_inventory.py $SKYLINEVICE_DUMP/shaders.rpf <out.tsv>
  py -3.12 -I -B tools/shader/extract_inventory.py $SKYLINEVICE_DUMP/shaders.rpf --inventory <out.tsv> --out <dir>/in
  lower_all --manifest <dir>/in/manifest.tsv --out <dir> --report <dir>/lower-report.tsv   (sv-shader, --features fxdb)
Emits names and fingerprints only, no shader bytes.
"""
import csv
import mmap
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from r30_w4_programs import parse  # noqa: E402

FIELDS = ('effect effect_ordinal technique selector variation pass family ordinal '
          'program key header_fnv code_fnv code_len local').split()


def main():
    archive, out = Path(sys.argv[1]), Path(sys.argv[2])
    with archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        rows = parse(data, 0x40000, {'deferred_tiled': None})
    with out.open('w', encoding='utf-8', newline='') as f:
        writer = csv.writer(f, delimiter='\t', lineterminator='\n')
        writer.writerow(FIELDS)
        writer.writerows(rows)
    for row in rows:
        print(row[2], row[3], row[4], row[6], row[7], row[8])


if __name__ == '__main__':
    main()
