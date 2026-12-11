"""Bounded numeric diagnostic for a manifest-owned record; no raw payload output."""
import argparse
import csv
import io
import struct
import types
from collect import SOURCES, blob, digest
from parser import need, number, parse

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('carrier', choices=SOURCES)
ap.add_argument('offset', type=lambda v: int(v, 0))
args = ap.parse_args()
rows = csv.DictReader(io.StringIO(blob('records.tsv').decode()), delimiter='\t')
row = next(r for r in rows if int(r['sl00_start'], 16) == args.offset and
           (r['origin'] == 'archive_sgd5_stage') == (args.carrier == 'archive'))
with open(SOURCES[args.carrier][0], 'rb') as f:
    m = args.offset
    f.seek(m)
    raw = f.read(int(row['sl00_bytes']))
need(digest(raw) == row['sl00_sha256'], 'record pin')
a, b, root = [int(row[k]) for k in ('schema_end_relative', 'packed_bytes', 'root_relative')]
print('record', row)
p = 16
while p < a:
    start = p
    tag, p = number(raw, p, a)
    fields = []
    while True:
        x, y = raw[p:p + 2]
        p += 2
        if x == y == 0:
            break
        fields.append((x, hex(y)))
    print('schema', start, tag['value'], fields)
for lo, hi, name in [(a + b, root, 'middle'), (root, len(raw), 'root')]:
    p = lo
    values = []
    while p < hi:
        token, p = number(raw, p, hi)
        values.append((token['span'], token['value']))
    print(name, values[:240], 'total', len(values))
try:
    parsed = parse(raw, a, b, root)
    print('accepted', len(parsed['nodes']))
except ValueError as ex:
    print('rejected', str(ex))
