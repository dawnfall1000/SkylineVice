"""Extract the pass-linked r30-w4 shader inventory from the local retail FXDB.

Writes one sgaProg blob per mounted stage, including all ShallowWaterSim and
WaterSimMgr passes, and a manifest recording the actual paired VS for each PS's
representative pass. Keep outputs under ignored target/:
original shader bytes and generated variants must never be committed.

  py -3.12 -B tools/shader/extract_inventory.py $SKYLINEVICE_DUMP/shaders.rpf [--inventory TSV] [--out DIR]
"""

import argparse
import csv
import mmap
import struct
import sys
from collections import defaultdict
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'census'))
from r30_w4_programs import Cursor, parse  # noqa: E402

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from dump_path import map_readonly  # noqa: E402

ARCHIVE_OFFSETS = (0x40000, 0xe980000)
WATER_EFFECTS = ('shallowwatersim', 'watersimmgr')
INVENTORY_FIELDS = ('effect effect_ordinal technique selector variation pass family ordinal '
                    'program key header_fnv code_fnv code_len local').split()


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


def extract_inventory(archive, out, inventory=(), all_effects=WATER_EFFECTS):
    techniques = defaultdict(set)
    for effect, _, technique, *_ in inventory:
        techniques[effect.lower()].add(technique)
    selection = dict(techniques) | dict.fromkeys(all_effects)
    all_effects = frozenset(all_effects)

    out.mkdir(parents=True, exist_ok=True)
    wanted = {}
    with map_readonly(archive) as data:
        banks = {off: stage_tables(data, off) for off in ARCHIVE_OFFSETS}
        membership = defaultdict(list)
        vertices = {}
        extra = []
        for off in banks:
            for row in parse(data, off, selection):
                text_row = tuple(map(str, row))
                if off not in membership[text_row]:
                    membership[text_row].append(off)
                if row[0].lower() in all_effects:
                    extra.append((off, text_row))
                if row[6] == 0:
                    vertices[(off, row[1], row[5])] = row[7]
        missing = set(all_effects) - {row[0].lower() for _, row in extra}
        if missing:
            raise ValueError(f'no mounted pass-stage links for {sorted(missing)}')
        found = {}

        def extract(off, family, ordinal):
            identity = (off, family, ordinal)
            if identity not in found:
                _, key, start, end = banks[off][family][ordinal]
                blob = out / f'{off:x}-{family}-{ordinal}-{key:016x}.sga'
                blob.write_bytes(data[start:end])
                found[identity] = blob.name
            return found[identity]

        def emit(off, row):
            effect, effect_ordinal, _, _, _, pass_ordinal, family, ordinal, program, key, _, code_fnv, code_len, _ = row
            family, ordinal = int(family), int(ordinal)
            identity = (off, family, ordinal)
            if identity in wanted:
                return
            vertex_ordinal = vertices[(off, int(effect_ordinal), int(pass_ordinal))] if family == 1 else None
            vertex_blob = extract(off, 0, vertex_ordinal) if vertex_ordinal is not None else ''
            wanted[identity] = (key, family, ordinal, program, effect, code_len, code_fnv, hex(off),
                                extract(*identity), vertex_ordinal, vertex_blob)

        # Keep the existing representative pass (and pairing) whenever the base inventory already names the stage.
        for row in inventory:
            matches = membership[row]
            if len(matches) != 1:
                raise ValueError(f'{row[8]}/{row[9]}: expected one matching mounted pass-stage link, found {len(matches)}')
            emit(matches[0], row)
        for off, row in extra:
            emit(off, row)

    fields = ['key', 'family', 'ordinal', 'program', 'effect', 'code_len', 'code_fnv', 'archive_offset',
              'blob', 'vertex_ordinal', 'vertex_blob']
    with (out / 'manifest.tsv').open('w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(fields)
        w.writerows(wanted.values())
    print(f'{len(inventory)} inventory links + {len(extra)} all-effect links, '
          f'{len(wanted)} unique mounted stages extracted')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('archive', type=Path)
    ap.add_argument('--inventory', type=Path, default=Path('target/census/r30-shader-programs-w4.tsv'))
    ap.add_argument('--out', type=Path, default=Path('target/shader-cache/in'))
    args = ap.parse_args()

    with args.inventory.open(encoding='utf-8', newline='') as f:
        inventory = [tuple(row[k] for k in INVENTORY_FIELDS) for row in csv.DictReader(f, delimiter='\t')]
    extract_inventory(args.archive, args.out, inventory)


if __name__ == '__main__':
    main()
