"""Join recovered PS5 bindings, Scarlett ranges and the SHA-identified RBF0 presets.

The local --rbf-decoder produces XML from the SHA-identified --preset-rbf
archive entry. The checked-in TSV is the UI catalog.
"""
import argparse
import csv
import hashlib
import mmap
import re
import struct
import subprocess
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
RBF_SHA = '15e1243dc0d55c46aa625a8bbcffda8f5f858038d339b16fd0b64b7f1c07ad63'
TYPES = {0: 'bool', 5: 'int32', 6: 'uint32', 7: 'float32', 14: 'enum32'}
LEVELS = ['Low', 'Medium', 'High', 'Ultra', 'Custom']
STRUCTS = {
    'graphics': (0x10, 0x0AB75BE0), 'advancedGraphics': (0x90, 0x0AB77150),
    'video': (0x1D0, 0x0AB776E0), 'ai': (0x220, 0x0AB70E50),
    'audio': (0x240, 0x0AB710D8), 'population': (0x260, 0x0AB70F20),
    'physics': (0x278, 0x0AB777A8),
}
UPSCALE = {'graphics.taa', 'graphics.fsrQuality', *('advancedGraphics.' + name for name in (
    'scalingMode', 'fsrSharpen', 'sharpenEnabled', 'sharpenIntensity', 'manualMipBias'))}


def joaat(name):
    mask = 0xffffffff
    h = 0
    for c in name.encode('ascii'):
        h = (h + c) & mask
        h = (h + (h << 10)) & mask
        h ^= h >> 6
    h = (h + (h << 3)) & mask
    h ^= h >> 11
    return (h + (h << 15)) & mask


class RetailElf:
    def __init__(self, data):
        assert data[:6] == b'\x7fELF\x02\x01'
        self.data = data
        offset, = self.read_file('<Q', 0x20)
        size, count = self.read_file('<HH', 0x36)
        self.programs = [self.read_file('<II6Q', offset + size * i) for i in range(count)]
        dynamic = next(p for p in self.programs if p[0] == 2)
        tags = dict(struct.iter_unpack('<QQ', data[dynamic[2]:dynamic[2]+dynamic[5]]))
        at = self.file_offset(tags[7], tags[8]); assert tags[9] == 24
        self.relative = {va: val for va, kind, val in struct.iter_unpack('<QQq', data[at:at+tags[8]]) if kind == 8}

    def file_offset(self, va, length, flags=0):
        for kind, prot, off, start, _, size, _, _ in self.programs:
            if kind == 1 and prot & flags == flags and start <= va and va + length <= start + size:
                return off + va - start
        raise ValueError(f'not file backed: {va:#x}')

    def read_file(self, fmt, offset):
        return struct.unpack_from(fmt, self.data, offset)

    def read(self, fmt, va):
        return self.read_file(fmt, self.file_offset(va, struct.calcsize(fmt)))

    def name(self, va):
        length, = self.read('<B', va)
        raw, = self.read(f'<{length}s', va+1)
        decoded = bytes(c ^ (0x9e*(j+1) & 255) for j, c in enumerate(raw))
        assert decoded[-1] == 0
        return decoded[:-1].decode('ascii')

    def enum_names(self, record):
        desc = self.relative[record+0x2c]
        entries, names = self.relative[desc], self.relative[desc+8]
        count, = self.read('<H', desc+0x1c)
        result = []
        for i in range(count):
            hash_, number = self.read('<II', entries + i*12)
            name = self.name(self.relative[names+i*8])
            assert (number, hash_) == (i, joaat(name))
            result.append(name)
        return result

    def members(self, descriptor, base, prefix):
        table = self.relative[descriptor]
        count, = self.read('<H', table + 1)
        offsets = self.read(f'<{count}H', table + 3)
        members = self.read(f'<{count}I', descriptor + 0x12)
        for i, (start, storage) in enumerate(zip(offsets, members)):
            name_va = self.relative[table + 3 + count*2 + (i+1)*8]
            leaf = self.name(name_va)
            record = table + start
            hash_, kind = self.read('<IB', record + 0x18)
            assert hash_ == joaat(leaf), leaf
            if kind == 12:
                nested = {'uiResolution': 0x0AB77338, 'resolutionFullscreen': 0x0AB77338,
                          'refreshRate': 0x0AB773E8}
                yield from self.members(nested[leaf], base + storage, prefix + leaf + '.')
            elif kind in TYPES:
                yield prefix + leaf, (base + storage, record, TYPES[kind])


def leaves(node, prefix=''):
    for child in node:
        key = prefix + child.tag
        if len(child):
            yield from leaves(child, key + '.')
        else:
            yield key, (child.get('value') or child.text or '').strip()


def numeric(text):
    if text in LEVELS:
        return str(LEVELS.index(text))
    if text in ('true', 'false'):
        return str(int(text == 'true'))
    return text if re.fullmatch(r'-?\d+(\.\d+)?', text) else ''


BINDINGS_FILE = Path(__file__).with_name('quality-knobs-live-bindings.tsv')
CATALOG_HEADER = ('key page engine_group type min max step enum_labels parser_elf_va parser_pe_rva '
                  'storage app_storage published_state_elf_va apply_elf_va apply_pe_rva base_override pro_override '
                  'base_value pro_value timing overlay_before live_admission limits_evidence binding_evidence '
                  'serializer_enum_labels apply_head_bytes published_state_pe_rva').split()
LIVE_HEADER = 'live_class reader_elf_va live_choices live_evidence'.split()
# live_class -> timing label (None keeps the catalog timing). All are Blocked rows.
UNADMITTED = {'listener': 'Listener apply (not admitted)', 'renderer-init': 'Needs reload',
              'reader-found': None, 'apply-snapshot': None, 'unresolved': None}


def annotate_live(rows, elf):
    with BINDINGS_FILE.open(encoding='utf-8', newline='') as f:
        live = {r['key']: r for r in csv.DictReader(f, delimiter='\t')}
    for row in rows:
        a = dict(zip(CATALOG_HEADER, row, strict=True))
        override = live.pop(a['key'], None)
        if override is None:
            scope = {'Restart/reload': 'reload-candidate', 'Boot only': 'boot-candidate',
                     'Needs engine apply': 'apply-candidate'}.get(a['timing'], 'unresolved')
            evidence = ('Previous candidate kept; no new live admission.' if a['apply_elf_va'] else
                        'Static holder/getter scan found no proven apply chain. Parser and CPU collection copy do not establish subsystem consumption.')
            yield [*row, scope, '', '', evidence]
            continue
        if override['live_class'] in UNADMITTED:
            # Resolved-but-unadmitted classes keep the apply columns and never edit.
            assert override['live_admission'] == 'Blocked' and not override['apply_elf_va'], a['key']
            if UNADMITTED[override['live_class']]:
                a['timing'] = UNADMITTED[override['live_class']]
            yield [*(a[k] for k in CATALOG_HEADER), *(override[k] for k in LIVE_HEADER)]
            continue
        for k in ('apply_elf_va', 'live_admission'):
            a[k] = override[k]
        if override['apply_elf_va']:
            addr = int(a['apply_elf_va'], 16)
            offset = elf.file_offset(addr, 8, flags=1)
            a['apply_head_bytes'] = elf.data[offset:offset+8].hex()
            a['apply_pe_rva'] = f'0x{addr + 0x10000:08X}'
        a['timing'] = {'recurring': 'Recurring engine apply', 'reload': 'Needs reload',
                       'specific': 'Needs specific apply'}[override['live_class']]
        if override['live_admission'] == 'Admitted':
            a['limits_evidence'] = override['live_evidence']
        yield [*(a[k] for k in CATALOG_HEADER), *(override[k] for k in LIVE_HEADER)]
    assert not live, f'live audit names absent from the source catalog: {live.keys()}'


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for name in ('elf', 'scarlett', 'domain-a', 'domain-b', 'preset-rbf', 'rbf-decoder', 'out'):
        ap.add_argument('--' + name, required=True, type=Path)
    args = ap.parse_args()
    assert hashlib.sha256(args.preset_rbf.read_bytes()).hexdigest() == RBF_SHA
    # Parse only local decoder output of the hash-pinned RBF, not user-supplied XML.
    subprocess.run([sys.executable, str(args.rbf_decoder), str(args.preset_rbf)], check=True)
    collection = ET.parse(str(args.preset_rbf) + '.xml').getroot().find('presets')
    assert collection is not None
    profiles = {}
    for item in collection:
        system = item.find('system')
        assert system is not None
        profiles[item.attrib['key']] = dict(leaves(system))
    ps5, pro = [profiles[key] for key in ('0xCAFED00D', '0xCAFEBABE')]
    assert (len(ps5), len(pro)) == (76, 80)
    bindings = {}
    for path in (args.domain_b, args.domain_a):
        with path.open(encoding='utf-8', newline='') as f:
            for row in csv.DictReader(f, delimiter='\t'):
                bindings[row['knob']] = row
                for profile, column in ((ps5, 'base_0xcafed00d_override'), (pro, 'pro_0xcafebabe_override')):
                    if column in row:
                        prior = row[column]
                        assert (row['knob'] in profile) == (prior != '(omitted)'), row['knob']
                        if prior != '(omitted)':
                            assert float(prior.split()[0]) == float(numeric(profile[row['knob']])), (row['knob'], prior)
    with args.elf.open('rb') as binary, mmap.mmap(binary.fileno(), 0, access=mmap.ACCESS_READ) as data:
        assert hashlib.sha256(data).hexdigest() == ELF_SHA
        elf = RetailElf(data)
        members = dict(row for prefix, (base, va) in STRUCTS.items() for row in elf.members(va, base, prefix + '.'))
        ratios = zip(elf.read('<15I', 0x09EA2818), elf.read('<15I', 0x09EA2854))
        scales = ['Native'] + [f'{n}:{d}' for n, d in ratios]
        rows = []
        group = ""
        for line in args.scarlett.read_text(encoding='utf-8').splitlines():
            if line.startswith('#### '):
                group = line[5:]
            if not line.startswith('| `'):
                continue
            key, _, ty, _, _, limits, reset, scarlett_apply, *_ = [col.strip(' `') for col in line.split('|')[1:-1]]
            offset, record, kind = members[key]
            stock = bindings.get(key)
            if stock:
                assert offset == int(stock['ps5_member_offset'], 16), key
                assert kind == stock['type'].replace('bool8', 'bool'), (key, kind, stock['type'])
                default = stock['console_default']
                records = re.findall(r'parser (?:record )?(0x[0-9a-fA-F]+)', stock['evidence'])
                assert record in [int(v, 16) for v in records], key
            else:
                assert key in ('graphics.mirrorQuality', 'graphics.reflectionQuality')
                default = '0 (PS5 console-default store at ' + ('0x03F71497)' if 'mirror' in key else '0x03F7149C)')
            apply = stock['apply_function_elf_va'] if stock else ''
            vf = lambda va: f'0x{va:08X}'
            rvas, heads = [], []
            for va in apply.split(';') if apply else []:
                address = int(va, 16)
                at = elf.file_offset(address, 8, flags=1)
                heads.append(data[at:at+8].hex())
                rvas.append(vf(address + 0x10000))
            states = stock['engine_state_elf_va'] if stock else ''
            state_rvas = []
            for va in states.split(';') if states else []:
                address = int(va, 16)
                assert any(p[0] == 1 and p[3] <= address < p[3] + p[6] for p in elf.programs), (key, va)
                state_rvas.append(vf(address + 0x10000))
            initial = re.match(r'^-?\d+(\.\d+)?', default)
            initial = initial[0] if initial else ''
            p0, p1 = numeric(ps5.get(key, '')), numeric(pro.get(key, ''))
            assert p0 or key not in ps5, key
            assert p1 or key not in pro, key
            source = 'Scarlett reference only; not a PS5 clamp proof'
            bounds = re.match(r'^(-?[\d.]+)\.\.(-?[\d.]+)(?: step (-?[\d.]+))?', limits)
            low, high, step = [(x or '1') for x in bounds.groups()] if bounds else ('', '', '')
            engine_names = elf.enum_names(record) if kind == 'enum32' else []
            names = engine_names.copy()
            if kind == 'bool':
                low, high, step, names = '0', '1', '1', ['Off', 'On']
                source = 'PS5 boolean storage'
            elif ty == 'enum/ScalingMode':
                assert [f'Mode{n.replace(":", "o")}' for n in scales[1:]] == engine_names[1:]
                names = [f'{name} ({scale})' for name, scale in zip(engine_names, scales)]
                source = 'PS5 ScalingMode serializer and ratio tables 0x09EA2818/0x09EA2854'
            elif ty == 'enum/QualityLevel' and bounds:
                assert engine_names[:5] == LEVELS
                names = engine_names[:int(high)+1]
                if key == 'graphics.taa':
                    names = ['Off', 'Medium', 'High']
                if key in ('graphics.waterQuality', 'graphics.volumetricsQuality'):
                    high = '4'; names = LEVELS.copy()
                    if key == 'graphics.waterQuality':
                        names[3] = ''  # no standard water preset 3
            elif key == 'advancedGraphics.imposterQuality':
                low, high, step, names = '0', '3', '1', LEVELS[:4]
                source = 'PS5 table-indexed apply; census apply site 0x03F7426D'
            elif key == 'graphics.fsrQuality':
                names = ['Off', '1 (76.9%)', '2 (66.7%)', '3 (58.8%)', '4 (50%)']
                source = 'PS5 mode-5 extent table; not a mode-6/provider selector'
            if key == 'advancedGraphics.lodScale':
                source = 'PS5 derived-distance consumer 0x063B3330 clamps to [0,1]'
            page = ('Display' if group == 'Display and HDR' else 'Upscaling' if key in UPSCALE
                    else 'Ray Tracing' if group == 'Ray tracing' else 'Graphics' if key.startswith('graphics.')
                    else 'Advanced Graphics')
            timing = ('Unverified' if not apply else 'Boot only' if 'only on first apply' in scarlett_apply
                      else 'Restart/reload' if reset == 'yes' or key in ('advancedGraphics.bvhQuality',
                      'advancedGraphics.vehicleHDCount', 'advancedGraphics.weaponMaxTextureQuality',
                      'advancedGraphics.pedPropMaxTextureQuality', 'advancedGraphics.vehicleMaxTextureQuality')
                      else 'Needs engine apply')
            # Until an admitted engine boundary exists, no slider expands past either
            # console preset. Unknown ranges remain read-only rather than guessed.
            rows.append([key, page, group, kind, low, high, step, '|'.join(names), vf(record), vf(record+0x10000),
                         f'collection+0x{offset:X}', f'app+0x{offset+0xC18:X}', states,
                         apply, ';'.join(rvas), p0, p1, p0 or initial, p1 or initial, timing, 'No', 'Blocked',
                         source + '; no beyond-console edits admitted', (stock['evidence'] if stock else default), '|'.join(engine_names), ';'.join(heads), ';'.join(state_rvas) or '-'])
        assert len(rows) == len({row[0] for row in rows}) == 132
        rows = list(annotate_live(rows, elf))
    with args.out.open('w', encoding='utf-8', newline='') as f:
        writer = csv.writer(f, delimiter='\t', lineterminator='\n')
        writer.writerow(CATALOG_HEADER + LIVE_HEADER)
        writer.writerows(rows)


if __name__ == '__main__':
    main()
