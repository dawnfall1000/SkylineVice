"""Read local retail FXDB pass links/signatures. Emits no original or generated shader bytes."""

import argparse
import csv
import mmap
import struct
from collections import Counter
from pathlib import Path


class Cursor:
    def __init__(self, data, offset):
        self.data = data
        self.at = offset

    def get(self, n):
        value = self.data[self.at:self.at + n]
        if len(value) != n:
            raise ValueError(f"short FXDB field at {self.at:#x}")
        self.at += n
        return value

    def u32(self):
        return struct.unpack('<I', self.get(4))[0]

    def sized(self):
        return self.get(self.u32())

    def array(self, pitch):
        return self.get(self.u32() * pitch)

    def name(self):
        return self.get(self.get(1)[0]).rstrip(b'\0').decode('ascii')


def fnv(data):
    out = 0xcbf29ce484222325
    for byte in data:
        out = ((out ^ byte) * 0x100000001b3) & 0xffffffffffffffff
    return f'{out:016x}'


def stage_meta(data, item, family):
    name, key, start, end = item
    assert data[start:start + 8] == b'sgaProg\0'
    hl, cl = struct.unpack_from('<II', data, start + 8)
    code_at = start + 16 + hl
    assert code_at + cl == end
    if family == 0 and key == 0xe3551e90bc4958a3:
        # VS_Common body after the hardware primitive export: the two masks,
        # two MADs, position export and end. CPU-only byte receipt.
        expected = {
            0x40: 0x34040a81, 0x44: 0x36060a82, 0x50: 0x36040482,
            0x5c: 0xd5410003, 0x60: 0x03ce06f4, 0x64: 0xd5410002,
            0x68: 0x03ca04f5, 0x6c: 0xf80008cf, 0x70: 0x01000203,
            0x74: 0xbf810000,
        }
        for pc, word in expected.items():
            assert struct.unpack_from('<I', data, code_at + pc)[0] == word, hex(pc)
    header = data[start + 16:code_at]
    local = '-'
    if family == 5:
        regs_at = 0x20 + struct.unpack_from('<Q', header, 0x20)[0]
        regs = dict(struct.unpack_from('<II', header, regs_at + i * 8) for i in range(header[0x5c]))
        dimensions = (0x207, 0x208, 0x209)
        # Fused callback stages may be referenced in the compute family without
        # a standalone dispatch register triplet. Keep their real signatures.
        if all(k in regs for k in dimensions):
            local = 'x'.join(str(regs[k]) for k in dimensions)
    return name, f'{key:016x}', fnv(header), fnv(data[code_at:end]), cl, local


def parse(data, offset, wanted, *, effect_names=None):
    """Resolve selected pass-stage links; optionally collect all effect names."""
    r = Cursor(data, offset)
    assert r.get(4) == b'SGD5'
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
    rows = []
    metadata = {}
    for effect in range(r.u32()):
        name = r.name()
        if effect_names is not None:
            effect_names.append((name, effect))
        r.u32()  # retail CPU effect trailing-allocation size
        refs = [tuple(x[0] for x in struct.iter_unpack('<I', r.array(4))) for _ in range(6)]
        r.get(0x50)
        for pitch in (0x10, 0x18, 0x44, 0x24):
            r.array(pitch)
        techniques = r.array(4)
        passes = r.array(24)
        r.array(4)
        n = r.u32()
        if n != 0x80000000:
            r.get(n)
        r.sized()
        r.sized()
        for _ in range(r.u32() & 0x00ffffff):
            n = r.u32()
            r.get(4 if n == 0x80000000 else n)
        names = r.sized()
        if name.lower() not in wanted:
            continue
        for i, (word,) in enumerate(struct.iter_unpack('<I', techniques)):
            name_at, first, count = word & 0x7fff, (word >> 15) & 0x1ff, word >> 24
            tech = names[name_at:names.index(b'\0', name_at)].decode('ascii')
            selected = wanted[name.lower()]
            if selected is not None and tech not in selected:
                continue
            for v in range(count):
                at = (first + v) * 24
                selectors = passes[at:at + 6]
                families = (5,) if selectors[5] else range(5)
                for family in families:
                    sel = selectors[family]
                    if not sel:
                        continue
                    ordinal = refs[family][sel - 1]
                    key = (family, ordinal)
                    if key not in metadata:
                        metadata[key] = stage_meta(data, stages[family][ordinal], family)
                    rows.append((name, effect, tech, i, v, first + v, family, ordinal, *metadata[key]))
    return rows


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('archive', type=Path)
    ap.add_argument('out', type=Path)
    args = ap.parse_args()
    with args.archive.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        rows = parse(data, 0x40000, {
            'shadowsmartblit': {'copyDepthBlit', 'computeDepthCopy'},
            'weathering': {'Weathering', 'TiledWeathering', 'heightMap_esmGaussianHorizontal9Compute',
                           'heightMap_esmGaussianVertical9Compute', 'weatheringvolume_draw'},
            'instanceculling': {'Prop', 'Slod'},
            'texturecompression': None,
        })
        rows += parse(data, 0xe980000, {
            'scaleform_shaders_base': {'SF_VertexEAlpha', 'SF_TexTGCxformEAlphaDither'},
            'scaleform_shaders_base2': {'SF_BatchVertexCxformEAlpha'},
        })
    identity = {(t, i, v, family): (ordinal, key, code, wg)
                for _, _, t, i, v, _, family, ordinal, _, key, _, code, _, wg in rows}
    pins = {
        ('copyDepthBlit', 0, 0, 0): (2596, 'e4d01a202ea5e92d', '2c746dc9904654ea', '-'),
        ('copyDepthBlit', 0, 0, 1): (2910, '803e1c6d21bb7e44', 'bfe2bb18b4b36bac', '-'),
        ('computeDepthCopy', 1, 0, 5): (1335, 'd65b2bc886f68dae', '017e0941b8f7667c', '16x16x1'),
        ('Weathering', 0, 1, 0): (303, 'e3551e90bc4958a3', '8ca2237ac3cf1ab1', '-'),
        ('Weathering', 0, 2, 0): (303, 'e3551e90bc4958a3', '8ca2237ac3cf1ab1', '-'),
        ('Weathering', 0, 4, 5): (3147, 'fb8bd27418104732', 'a4d9b5262729730f', '8x8x1'),
        ('Weathering', 0, 5, 5): (3148, 'c5de27e38a8afc27', 'aac186305eb9c60d', '8x8x1'),
    }
    for link, check in pins.items():
        assert identity.get(link) == check, (link, identity.get(link), check)
    fields = ('effect effect_ordinal technique selector variation pass family ordinal '
              'program key header_fnv code_fnv code_len local').split()
    with args.out.open('w', encoding='utf-8', newline='') as f:
        writer = csv.writer(f, delimiter='\t', lineterminator='\n')
        writer.writerow(fields)
        writer.writerows(rows)
    print(len(rows), dict(Counter((r[0], r[2]) for r in rows)))


if __name__ == '__main__':
    main()
