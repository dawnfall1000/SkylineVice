"""CPU-only byte and historical-capture receipt for the retail service audit."""
import argparse
import csv
import io
import json
from pathlib import Path
import struct
import subprocess

from r53_w4_services import elf_imports, table

CALLS = {
    0x0449C706: 0x0449D640, 0x01848D83: 0x06F68330, 0x06F6841B: 0x040C1BE0,
    0x0449B3A7: 0x082DE160, 0x082DE33A: 0x082D7000, 0x082D7068: 0x08F67D00,
    0x02CF892D: 0x085BCAD0, 0x082DEAA4: 0x02CF8890, 0x02CF8197: 0x02CF8890,
    0x06569626: 0x085C5A40, 0x06569666: 0x085BCAD0, 0x0656976F: 0x08F67E90,
    0x085BCB02: 0x085C04B0, 0x085BCB60: 0x085C0560, 0x085BCB6A: 0x085C06E0,
    0x085BCB74: 0x085C0720, 0x085BCB7E: 0x085C1050, 0x085C06FA: 0x08F67D70,
    0x085C04DC: 0x08F67D30, 0x085C0504: 0x08F67D40, 0x082EBCE7: 0x08F67E80,
    0x06C245A9: 0x082EB610, 0x085C6147: 0x08F67E70,
    0x0262BC89: 0x08F67BE0, 0x085C1847: 0x085C1A80, 0x085C3070: 0x085C1A80,
    0x044A0982: 0x08F67310,
}
NAMES = {
    0x085BCAD0: ('PollSelectedRetailCommonDialog', 'Switches kinds 1..5 to distinct status handlers; then handles store-icon visibility only when busy bit 4 is clear. Static; no first-menu dispatch witness.'),
    0x065695C0: ('ShowRetailSaveNoSpaceDialogAndWait', 'Registered at 06567FE2/06567FFC in 0E061760; Mount3 error 809F000A selects callback. Open mode=3, then pumps 085BCAD0 until 0E428260 != 2. Static.'),
    0x085C06E0: ('PollRetailSaveDialogBusy', 'Writes UpdateStatus return to 0E428260 and clears bit 4 at 3. No GetResult or Close in this function. Static.'),
    0x085C04B0: ('PollRetailMessageDialogBusyAndResult', 'Status 3 clears bit 4, then retrieves and publishes the message result. Static.'),
    0x085C81A0: ('QueueRetailPremiumEventFollowup', 'Registered at 082D705A/68; event type 1, eligible user/state and further request predicates gate a per-user queued record. Not a general readiness publication. Static.'),
    0x0262BC50: ('RefreshRetailLocalUserNpState', 'Successful GetState with state != 2 skips online ID/account work and returns true for local user. Errors in GetState return false. Static.'),
}


def main(base, out):
    imports = list(elf_imports(base/'_decomp/ps5-retail/eboot.elf'))
    relevant = sorted((t.split('#')[0], m, *p) for t,m,_,p,_ in imports
                      if 'SaveDataDialog' in m or 'MsgDialog' in m)
    assert {nid for nid,mod,*_ in relevant if 'SaveDataDialog' in mod} == {
        's9e3+YpRnzw', '4tPhsP6FpDI', 'KK3Bdg1RWK0', 'YuH2FA7azqQ'}
    stock = {}
    queue = []
    mode_sites = {0x065696AB: '48be9800000003000000', 0x06569714: '48897030'}
    for title, name in ((base/'_decomp/ps5-retail/eboot.elf', 'elf'),
                        (base/'target/ps5-boot-current/retail.exe', 'stock'),
                        (base/'target/wk-integ-r21/retail.exe', 'stage')):
        data = title.read_bytes()
        if name == 'elf':
            assert data[:4] == b'\x7fELF'
            phoff, = struct.unpack_from('<Q', data, 32)
            count, size = struct.unpack_from('<HH', data, 56)[0], struct.unpack_from('<H', data, 54)[0]
            spans = [(v, n, p) for kind,_,p,v,_,n,_,_ in [struct.unpack_from('<II6Q',data,phoff+i*size) for i in range(count)] if kind == 1]
        else:
            h, = struct.unpack_from('<I',data,0x3c)
            assert data[h:h+4] == b'PE\0\0'
            count, optional = struct.unpack_from('<H12xH',data,h+6)
            spans = [(v-0x10000,n,p) for _,v,n,p in [struct.unpack_from('<4I',data,h+24+optional+i*40+8) for i in range(count)]]
        def read(va, size):
            offset = next(p+va-v for v,n,p in spans if v <= va and va+size <= v+n)
            return data[offset:offset+size]
        cells = {va:read(va,5) for va in CALLS}
        for va, expected in mode_sites.items():
            assert read(va,len(expected)//2).hex() == expected, (name, hex(va))
        if name == 'elf':
            stock = cells
            for va, target in CALLS.items():
                b = stock[va]
                assert b[0] == 0xe8 and va+5+int.from_bytes(b[1:], 'little', signed=True) == target, hex(va)
            assert read(0x0656966B,7)[-1] == 2
            queue = [dict(va=f'0x{va:08X}', name=n, kind='function', expected_bytes=read(va,8).hex(), comment=c) for va,(n,c) in NAMES.items()]
        elif name == 'stock':
            assert cells == stock
        else:
            changed = [f'{pc:08X}' for pc in CALLS if cells[pc] != stock[pc]]
            print('Different staged calls among focused edges:', changed)
    def capture(file):
        text = subprocess.check_output(['git', 'show', f'rendermap/r21-p16:target/census/{file}'], cwd=base, encoding='utf-8')
        return list(csv.DictReader(io.StringIO(text), delimiter='\t'))
    tree = capture('menu-path-tree.tsv')
    indirect = capture('menu-x1-indirect.tsv')
    observed = capture('menu-x1-observed-producers.tsv')
    sites = set(CALLS) | {0x0449C70B,0x01848C99,0x01A1FFA0,0x01A21276,0x0113D118,0x085AEF50,0x085C1A80,0x082DE670,0x085BCAD0,0x065695C0}
    rows = []
    for pc in sorted(sites):
        h = f'{pc:08X}'
        by = lambda table, key: [r for r in table if r.get(key,'').upper() == h]
        samples = by(tree, 'sample_site')
        callers = [r for r in tree if f'@{h}' in r['call_chain'] and r not in samples]
        rows.append((h, len(samples), len(callers), len(by(observed,'producer_va')), len(by(indirect,'site')), ';'.join(sorted({r['scheduler_anchor'] for r in samples if r['scheduler_anchor']}))))
    table(out/'capture-join.tsv', 'site_elf exact_sample_site saved_pc producer_ledger_rows indirect_callsite_rows sample_anchors'.split(), rows)
    (out/'byte-queue.json').write_text(json.dumps(queue, indent=2)+'\n', encoding='utf-8')
    print(len(CALLS), 'direct calls verified against ELF and stock PE;', len(sites), 'capture queries; dialog ELF imports:', relevant)


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('base', type=Path)
    p.add_argument('out', type=Path)
    a = p.parse_args()
    main(a.base, a.out)
