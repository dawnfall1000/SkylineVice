"""Offline receipt: retail save ABI/flow bytes and the pinned fresh-install provider answer.

Usage: py -3.12 -B tools/providers/check-retail-save-data.py D:/SkylineVice
Does not load a PRX, run the title, or touch any save directory.
"""
import argparse
import json
import mmap
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'census'))
from r53_w4_services import elf_imports


def run(root):
    elf = root / '_decomp/ps5-retail/eboot.elf'
    with elf.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        phoff, = struct.unpack_from('<Q', data, 32)
        size, count = struct.unpack_from('<HH', data, 54)
        spans = [struct.unpack_from('<II6Q', data, phoff + i * size) for i in range(count)]

        def read(va, length):
            pos = next(off + va - addr for kind, _, off, addr, _, filesz, _, _ in spans
                       if kind == 1 and addr <= va and va + length <= addr + filesz)
            return data[pos:pos + length]

        def check(va, hex_bytes):
            expected = bytes.fromhex(hex_bytes)
            assert read(va, len(expected)) == expected, f'{va:08X}'

        def call(va, target):
            check(va, 'e8' + struct.pack('<i', target - va - 5).hex())

        def table(va, case, target):
            assert va + struct.unpack('<i', read(va + 4 * case, 4))[0] == target

        # Open request RDI=RBP-0xC0; decode literal header from actual ELF bytes.
        check(0x065696AB, '48be')
        assert struct.unpack('<II', read(0x065696AD, 8)) == (0x98, 3)
        check(0x065696E5, 'c5fc114078c5fc114028c5fc114068c5fc114048c5fc114008')
        check(0x06569714, '48897030c740380100000048895040')
        check(0x065696D8, '4c89bdc0feffff')  # secondary +0x10: borrowed text pointer
        check(0x06569731, '8985c8feffff')    # secondary +0x18: text-present flag, not dir count
        check(0x06569737, '488d85b0feffff488dbd40ffffff')
        check(0x06569750, '48894748')
        check(0x06569761, 'c701080000004c89710848894f58')
        call(0x0656976F, 0x08F67E90)
        call(0x085C06FA, 0x08F67D70)

        # Boot enumeration: two actual jump-table entries and the worker publication.
        call(0x0659035C, 0x06572760)
        call(0x065728B2, 0x0656D5B0)
        table(0x09D2FE74, 1, 0x065728B2)
        table(0x09D2FE74, 3, 0x06572850)
        table(0x09D2FD60, 5, 0x0656E428)
        check(0x0656E39B, 'c705cb35af0700000000')  # clear accumulated count
        check(0x0656E3B0, 'c705ba35af0720000000')  # capacity 32
        check(0x0656E3D9, 'c7059535af0701000000')  # enumerate, including save-memory metadata
        check(0x0656E3E9, '488d05f073e901')       # worker 084057E0
        check(0x0656E406, '4889052335af07')       # callback -> [0E061930]
        check(0x084058AA, '48b85341564544415441')  # SAVEDATA%, followed by NUL
        check(0x084058D3, '48ba0300000001000000')  # MTIME=3, descending=1
        check(0x084058E7, '66c741082500')
        check(0x08405909, '48c783e801000000000000')  # null title ID
        check(0x0840591B, '488993f8010000')  # store sort key/order
        check(0x08405A10, '488db3a0010000488dbbe001000048894618')
        call(0x08405A22, 0x08F672C0)
        check(0x08405DBE, '83bba0010000000f8458140000')  # zero hits -> completion
        check(0x08407296, 'c605dfa6c50501')             # receipt=1
        check(0x0656E4DD, '44890d0411db05')             # publish [0C31F5E8]
        check(0x0657287A, '0f845c010000')               # zero saves -> return 0
        check(0x065903B9, 'b804000000')                 # success -> 4
        check(0x065903CC, '8905de2cab05')               # publish [0C0430B0]
        check(0x0449AF32, '833d7781ba0703')             # while state is 3

    registry = json.loads((root / 'target/ps5-boot-current/retail.registry.json').read_text(encoding='utf-8-sig'))
    relinks = {(r['nid'], int(r['targetOffset'], 16)): r for r in registry}
    imports = {t.split('#')[0]: (t, module, got, plt) for t, module, got, plt, kind in elf_imports(elf)
               if kind == 7 and 'SaveData' in module}
    for nid, va in {'dyIhnXq-0SM': 0x08F672C0, '4tPhsP6FpDI': 0x08F67E90,
                    'KK3Bdg1RWK0': 0x08F67D70, 's9e3+YpRnzw': 0x08F67DE0,
                    'YuH2FA7azqQ': 0x08F67E30}.items():
        token, _, got, plt = imports[nid]
        assert plt == [va] and relinks[token, got]['callSites'] == [f'0x{va:X}']
        if nid == 'dyIhnXq-0SM':
            assert relinks[token, got]['library'] == 'libSceSaveData.native.prx'

    prx = root / 'external/AnyPS5/core/libs/prx'
    provider = (prx / 'libSceSaveData.native/Export.cpp').read_text(encoding='utf-8')
    assert 'static constexpr char SAVE_DIR[] = "_sd";' in provider
    assert 'constexpr char MEM_DIR[] = "_sd_mem";' in provider
    assert 'return std::string(SAVE_DIR);' in provider
    search = provider.split('static int dirNameSearch(', 1)[1].split('int APS5_VABI sceSaveDataDirNameSearch(', 1)[0]
    contract = ['localResult.hit_num = 0;', 'localResult.set_num = 0;',
                'GuestCopyOut_nid_no_patch(result, &localResult, sizeof(localResult))',
                'const std::uint32_t key = localCond.key;', 'if (localCond.title_id != nullptr)',
                'const std::string root = save_root();', 'if (!path_is_directory(root)) {\n        return SAVE_DATA_OK;',
                'std::vector<Match> matches;', 'localResult.hit_num = static_cast<std::uint32_t>(matches.size());']
    positions = [search.index(text) for text in contract]
    assert positions == sorted(positions)
    patch = Path(__file__).with_name('save-data-dialog-no-space-anyps5.patch').read_text(encoding='utf-8')
    assert 'p.size == 0x98 && p.mode == 3 && p.disp_type == 1' in patch
    assert 'if (notice_type == 8)' in patch
    retail = patch.split('if (notice_type == 8)', 1)[1].split('SaveDataDialogItems items', 1)[0]
    assert 'g_status = SAVE_DATA_DIALOG_STATUS_FINISHED;' in retail and 'return SAVE_DATA_DIALOG_OK;' in retail
    assert 'p.items' not in retail and 'g_dir_name[0]' in retail
    print('ELF request layout and relocated imports verified; retail dialog path publishes FINISHED=3 before items decoding.')
    print('Static fresh-install receipt: valid SAVEDATA% search, missing/empty _sd -> OK, hit=0, set=0; worker completion feeds state 4.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root', type=Path)
    run(parser.parse_args().root)
