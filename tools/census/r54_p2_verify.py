"""Offline verification of the r54-p2 handshake cuts and the staged SDL pump.

Usage: py tools/census/r54_p2_verify.py D:/SkylineVice
Reads the preserved ELF, stock/staged PE, and stock import registry. Does not
start the title, debugger, or any device. Requires pefile.
"""

import argparse
import json
from pathlib import Path
import re
import struct

import pefile

PE_SHIFT = 0x10000
# Full instructions or entry prefixes at stock cuts; addresses are ELF VAs.
SITES = {
    0x0113C110: '488b07488d0d16000000',
    0x0113C130: '554889e541574156',
    0x0113C157: '803d9714e709008a059014e709',
    0x0113C25C: '881d9213e709',
    0x0113C262: 'e869b5e207',
    0x01848C99: '803d5449760901',
    0x01848CAD: '80b8b301000001',
    0x01848CCB: 'c6052349760900',
    0x01848CD7: 'e8d4ea7107',
    0x01848CDC: '8a051e087609',
    0x01848D4E: '66c740120400',
    0x01848D73: '488b3d4e73eb0b',
    0x0228C4FA: '41ff17',
    0x037D1BA6: 'e8f5100000',
    0x039798E4: '48c783ac01000000000001',
    0x04498850: '80b8b301000000',
    0x0449887F: 'c6056f4db10600',
    0x0449889F: 'e90cefac04',
    0x044988DF: '66c743120200',
    0x0449C820: 'e82b557604',
    0x0449D29E: 'e87de0c300',
    0x0449D2A3: '833d4603b10600',
    0x0449D2B1: 'e87ac4e600',
    0x05308142: 'e8a9f6c503',
    0x05308152: '48891d9f54ca05',
    0x053081DE: 'c5fc110532ee3a09',
    0x053081F5: 'e846be8c03',
    0x0555D182: '4c8b355ffc7808',
    0x0555D30C: 'c687b301000000',
    0x08BD1015: 'e8165fcbfa',
    0x08BD10E0: '554889e541574156',
    0x08BD137F: '41ff9424c0000000',
    0x08BD1836: 'c5fc1100',
    0x08C01F97: 'ff10',
}
POSTGROUP_HOOKS = {
    0x0449C70B: ('488b1d8ef58309', True),
    0x041E4C7F: ('66c740120300', False),
    0x04498849: ('488b0598458509', True),
}
PUMP_HOOK = (0x040C1BE0, bytes.fromhex('554889e54157'))
EVENT_SLOTS = {
    0x08F677B0: ('JTvBflhYazQ#B#C', 0x0A3EA990),
    0x08F677D0: ('IOnSvHzqu6A#B#C', 0x0A3EA9A0),
    0x08F677F0: ('BpFoboUJoZU#B#C', 0x0A3EA9B0),
}


def rel_target(code, ip, size):
    return ip + size + struct.unpack_from('<i', code, size - 4)[0]


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('repo', type=Path)
    args = cli.parse_args()
    root = args.repo
    stock_dir = root / 'target/ps5-boot-current'
    with (root / '_decomp/ps5-retail/eboot.elf').open('rb') as elf:
        stock = pefile.PE(str(stock_dir / 'retail.exe'), fast_load=True)
        stage = pefile.PE(str(root / 'target/wk-integ-r21/retail.exe'), fast_load=True)

        def elf_bytes(va, size):
            elf.seek(va + 0x4000)
            return elf.read(size)

        for va, hex_bytes in SITES.items():
            expected = bytes.fromhex(hex_bytes)
            assert elf_bytes(va, len(expected)) == expected, f'ELF {va:08X}'
            for label, pe in [('stock', stock), ('stage', stage)]:
                assert pe.get_data(va + PE_SHIFT, len(expected)) == expected, f'{label} {va:08X}'

        hooks = [(va, bytes.fromhex(h)) for va, (h, _) in POSTGROUP_HOOKS.items()] + [PUMP_HOOK]
        for va, expected in hooks:
            assert elf_bytes(va, len(expected)) == expected
            assert stock.get_data(va + PE_SHIFT, len(expected)) == expected
            patched = stage.get_data(va + PE_SHIFT, len(expected))
            assert patched[:1] == b'\xe9' and patched[5:] == b'\x90' * (len(expected) - 5)

        for va, (hex_bytes, rip_relative) in POSTGROUP_HOOKS.items():
            expected = bytes.fromhex(hex_bytes)
            rva = va + PE_SHIFT
            base = rel_target(stage.get_data(rva, 5), rva, 5)
            thunk_bytes = stage.get_data(base, 1024)
            # Find the replay immediately before the JMP back to the original continuation.
            width = len(expected)
            prefix = expected[:-4] if rip_relative else expected
            replays = []
            for i in range(len(thunk_bytes) - width - 4):
                if thunk_bytes[i:i + len(prefix)] != prefix or thunk_bytes[i + width] != 0xE9:
                    continue
                if rel_target(thunk_bytes[i + width:], base + i + width, 5) != rva + width:
                    continue
                if not rip_relative or rel_target(thunk_bytes[i:], base + i, width) == rel_target(expected, rva, width):
                    replays.append(i)
            assert len(replays) == 1, f'post-group replay {va:08X}'

        # The SDL main-thread hook calls one import and returns to the stock system-event body.
        pump_rva = PUMP_HOOK[0] + PE_SHIFT
        thunk = rel_target(stage.get_data(pump_rva, 5), pump_rva, 5)
        code = stage.get_data(thunk, 25)
        assert code[:6] == bytes.fromhex('4883ec08ff15')
        assert code[10:20] == bytes.fromhex('4883c408') + PUMP_HOOK[1]
        assert code[20] == 0xE9
        assert rel_target(code[20:], thunk + 20, 5) == pump_rva + len(PUMP_HOOK[1])
        stage.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_IMPORT']])
        pump_import = [e.address - stage.OPTIONAL_HEADER.ImageBase
                       for m in stage.DIRECTORY_ENTRY_IMPORT
                       for e in m.imports if e.name == b'skylinevice_pump_startup_output']
        assert pump_import == [rel_target(code[4:10], thunk + 4, 6)]

        registry = json.loads((stock_dir / 'retail.registry.json').read_text(encoding='utf-8'))
        for site, (nid, got) in EVENT_SLOTS.items():
            elf_plt = elf_bytes(site, 6)
            assert elf_plt[:2] == b'\xff\x25'
            assert rel_target(elf_plt, site, 6) == got
            for pe in (stock, stage):
                pe_plt = pe.get_data(site + PE_SHIFT, 6)
                assert pe_plt[:2] == b'\xff\x25'
                assert rel_target(pe_plt, site + PE_SHIFT, 6) == got + PE_SHIFT
            assert [(e['nid'], e['library'], e['relocationType']) for e in registry
                    if int(e['targetOffset'], 16) == got] == [(nid, 'libkernel.prx', 'R_X86_64_JUMP_SLOT')]

    probe = Path(__file__).resolve().parents[1] / 'boot/r54-p2-stage3-witness.cdb'
    probe_rows = re.findall(r'^bp(\d+) retail\+0x([0-9a-f]+) ', probe.read_text(encoding='utf-8'), re.M)
    assert len(probe_rows) == len({int(i) for i, _ in probe_rows}) == len({rva for _, rva in probe_rows}) == 17
    assert {int(rva, 16) - PE_SHIFT for _, rva in probe_rows} <= {*SITES, *POSTGROUP_HOOKS}
    print(f'{len(SITES)} stock cuts match both PEs; {len(hooks)} hooks replay stock, SDL thunk and 3 event slots verified; '
          f'{len(probe_rows)} unique static probe addresses checked (not run).')


if __name__ == '__main__':
    main()
