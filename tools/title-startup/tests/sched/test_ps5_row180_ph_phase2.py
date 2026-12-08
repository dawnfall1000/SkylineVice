"""Cut rework phase 2, family phg123 (row-180 post-hair G1-G3): GPU-free site check.

1. Each family installer, run over the original ELF, patches exactly the kept
   (class-4 / foreign) sites listed here and none of the removed ones.
2. With --stage-pe, every removed site holds the stock bytes of --stock-pe in
   the staged image, and every kept site is a jump into the shim.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_ph_phase2.py [--elf <eboot.elf>]
        [--stage-pe <retail.exe>] [--stock-pe <retail.exe>]
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import struct
from pathlib import Path

import installers.sched.attach_ps5_row180_ph_g1 as g1
import installers.sched.attach_ps5_row180_ph_g2 as g2
import installers.sched.attach_ps5_row180_ph_g3 as g3

_PE = 0x10000

# ELF VAs of the sites the phase-2 migration returned to stock.
REMOVED = {
    'g1': (
    0x0023CC3F, 0x0023CCD6, 0x0092545B, 0x009254CC, 0x0092557B, 0x009255E5, 0x06405B51, 0x06405B80,
    0x064D812B, 0x064D815E, 0x064D8197, 0x064D81BB, 0x064E8764, 0x064E87B7, 0x064E8806, 0x064E8812,
    ),
    'g2': (
    0x00193013, 0x0021C636, 0x0021C667, 0x0026AA1C, 0x011F5EE4, 0x011F5F6B, 0x011F5FBD, 0x0133CD12,
    0x024A2612, 0x02C1BF9B, 0x02C1BFB0, 0x02C1CC99, 0x02C1CCD8, 0x02C1CF9A, 0x02C1CFC2, 0x02C21182,
    0x02C211DE, 0x02C21235, 0x02C22A0A, 0x02C22A46, 0x02C22ED4, 0x02C22F04, 0x03160E5F,
    0x031613BE, 0x031613D3, 0x031619D7, 0x0323437D, 0x035093AB, 0x03509410, 0x035095D4, 0x035095E0,
    0x03509891, 0x035098EC, 0x035099DE, 0x0386A19B, 0x0386A1B5, 0x0386A1FC, 0x0386A216, 0x0386A25E,
    0x0386A278, 0x0386A2F4, 0x0386A30F, 0x0386A353, 0x0386A36E, 0x0386A3B2, 0x0386A3CD, 0x0386A455,
    0x0386A46F, 0x0386A4DF, 0x0386A4F9, 0x0386A55C, 0x0386A607, 0x06349176, 0x06349CB5, 0x063EF56F,
    0x063EF5AE, 0x063F1309, 0x063F1326, 0x063F13C0, 0x063F13DD, 0x063F16AF, 0x063F16D5,
    0x063F2ADF, 0x063F30F7, 0x063F316D, 0x063F5804, 0x063F5812, 0x063F581D, 0x063F5835, 0x063F5A82,
    0x063FD524, 0x063FF530, 0x064004A3, 0x0640064E, 0x06401D14, 0x06401D1B, 0x064049E6,
    0x06405D7C, 0x06491629, 0x06491640, 0x064E1AD2, 0x064E4CB5, 0x064E4CC1, 0x06505B09, 0x06505B1B,
    0x06505B4A, 0x06505BAA, 0x06505BBC, 0x06505BE4, 0x06505CC7, 0x065079D4, 0x06507EF3, 0x06508CDF,
    0x065092E7, 0x0699E640, 0x0699E677, 0x0699E6A3, 0x0699E6BF, 0x0699E6DB, 0x0699E707,
    ),
    'g3': (
    0x009355B7, 0x00935BDF, 0x02992E58, 0x036A243B, 0x036A29B6, 0x036AE2D7, 0x036AE8C4, 0x036B0F65,
    0x0384BFB0, 0x0384C037, 0x0384C08E, 0x041EB039, 0x041EB067, 0x041EB161, 0x041EB18F, 0x04249083,
    0x042490B2, 0x042491E6, 0x0424921E, 0x042497EB, 0x04249829, 0x0424986C, 0x042498A3, 0x042498E3,
    0x0424991A, 0x04249957, 0x04249997, 0x042499D4, 0x04249A0B, 0x04249C4B, 0x04249C86, 0x04249CC9,
    0x04249CFD, 0x04249D3E, 0x04249D71, 0x04249DAF, 0x04249DE2, 0x04249E1F, 0x04249E53, 0x0424A08B,
    0x0424A0C7, 0x0424A100, 0x0424A13C, 0x0424A175, 0x0424A1B2, 0x0424A3EF, 0x0424A42C, 0x0424A46A,
    0x0424A49D, 0x0424A4DE, 0x0424A519, 0x0424A555, 0x0424A590, 0x0424A5D3, 0x0424A60A, 0x0424A650,
    0x0424A683, 0x0424A6BC, 0x0424A6EF, 0x0424AD3B, 0x0424AD66, 0x0424B040, 0x0424B06B, 0x0424B583,
    0x0424B5AE, 0x0424B5EC, 0x0424B619, 0x0424B651, 0x0424B681, 0x0424B6BD, 0x0424B6EB, 0x0424B98C,
    0x0424B9B7, 0x0424B9F7, 0x0424BA24, 0x0424BA5E, 0x0424BA8E, 0x0424BAC6, 0x0424BAF4, 0x0424BBEC,
    0x0424BC17, 0x0424BC57, 0x0424BC84, 0x0424BCBE, 0x0424BCEE, 0x0424BD26, 0x0424BD51, 0x0424C356,
    0x0424C381, 0x0424C3B5, 0x0424C3E0, 0x0424C41C, 0x0424C444, 0x062FFAE1, 0x062FFB16, 0x062FFB4E,
    0x062FFB72, 0x062FFBA4, 0x062FFBC8, 0x06300064, 0x0630009E, 0x063000DD, 0x06300109, 0x06300144,
    0x06300170, 0x06300710, 0x0630074E, 0x06300789, 0x063007C0, 0x06300BBB, 0x06300BED, 0x063011B5,
    0x063011D9, 0x0630134E, 0x06301385, 0x0630140F, 0x06301441, 0x063014E0, 0x06301518, 0x063015BA,
    0x063015E5, 0x06301639, 0x0630165D, 0x0630169B, 0x063016C0, 0x063016F8, 0x06301720, 0x0630175C,
    0x06301780, 0x06301DFA, 0x063065FD, 0x0630802E, 0x0630813D, 0x0630E9BA, 0x0630EA2E, 0x0630EDDB,
    0x06312AE1, 0x06312BD5, 0x06313944, 0x06313C05, 0x0631EA84, 0x063278B7, 0x063278EC, 0x06327937,
    0x06327964, 0x063279AC, 0x063279D9, 0x06327A0F, 0x06327A3F, 0x06327A86, 0x06327AB4, 0x06327AF0,
    0x06327B1E, 0x06327B5A, 0x06327B85, 0x06327BBB, 0x06327BE9, 0x06327C23, 0x06327C51, 0x06327C8D,
    0x06327CB8, 0x06327CF4, 0x06327D1C, 0x06327D58, 0x06327D80, 0x06327DB6, 0x06327DDE, 0x06327E1C,
    0x06327E42, 0x06327E7C, 0x06327EA9, 0x06327EEF, 0x06327F1C, 0x06327F50, 0x06327F7A, 0x06328CE0,
    0x06328D17, 0x06328D59, 0x06328D92, 0x06328DD4, 0x06328E0F, 0x0632927F, 0x063292AC, 0x063296E1,
    0x0632F99F, 0x063316DC, 0x063317EB, 0x0633A80F, 0x064E0472, 0x08CF62E0,
    ),
}
# ELF VAs still patched by the family: class-4 readers (G1 C01 cluster, G1 C23
# nonempty guards, G2 draws/generated loads/feedback select, G3 selected GPU
# operations) and the two row-181 grid routes G2 places for attach_ps5_row181_rest.
KEPT = {
    'g1': (
    0x000515A4, 0x000515E7, 0x00051623, 0x00053B7C, 0x00053C1F, 0x00053F9F, 0x0012367D, 0x00125D88,
    0x00125E21, 0x00125F51, 0x00126117, 0x0012626E, 0x001262C4, 0x001264AB, 0x00126505, 0x00127413,
    0x00127483, 0x00939CF8, 0x0135362A, 0x01353681, 0x02253791, 0x025CEC34, 0x025CEC61, 0x025CEC91,
    0x025CECB0, 0x030F2B70, 0x030F6132, 0x032340C8, 0x0603752E, 0x0603782A, 0x0603786A, 0x060378A5,
    0x0603790B, 0x06037A32, 0x06037A98, 0x0628A9D7, 0x06405E2E, 0x06453940, 0x06454185, 0x064DFE73,
    0x064DFEC6, 0x064DFEE2, 0x064DFF35, 0x06F6F859, 0x06F6F8DA, 0x06F6FDF4, 0x06F6FE75,
    ),
    'g2': (
    0x0134F8B4, 0x025D33DE, 0x025D34E9, 0x0634A296, 0x0634A2AA, 0x06466EE5, 0x06466F48, 0x06466F86,
    0x06468FB8, 0x0646901B, 0x06469059,
    # r218: console acceleration-structure producers (02C22A80 rows, BB32 BLAS input).
    0x02C22A52, 0x063EF5BA, 0x06401496,
    ),
    'g3': (
    0x06304FCF, 0x0632F886, 0x0633D9DE,
    ),
}


def elf_reader(elf):
    phoff, = struct.unpack_from('<Q', elf, 32)
    entsize, count = struct.unpack_from('<HH', elf, 54)
    loads = [struct.unpack_from('<IIQQQQ', elf, phoff + entsize * i) for i in range(count)]

    def read_pe(rva, size):
        va = rva - _PE
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return bytes(elf[offset + va - start:offset + va - start + size])
        raise ValueError(f'not file-backed: {va:#x}')

    return read_pe


def pe_reader(data):
    pe, = struct.unpack_from('<I', data, 0x3c)
    count, = struct.unpack_from('<H', data, pe + 6)
    optional, = struct.unpack_from('<H', data, pe + 20)
    start = pe + 24 + optional
    sections = [struct.unpack_from('<IIII', data, start + i * 40 + 8) for i in range(count)]

    def read(rva, size):
        for virtual, va, raw_size, raw in sections:
            if va <= rva and rva + size <= va + max(virtual, raw_size):
                return data[raw + rva - va:raw + rva - va + size]
        raise ValueError(f'not file-backed: RVA {rva:08x}')
    return read


def installed(read_pe):
    sites = {}
    for name, install, kwargs in (
        ('g1', g1.install_row180_ph_g1, {'groups': ('C01', 'C23')}),
        ('g2', g2.install_row180_ph_g2, {'row181_grid': True}),
        ('g3', g3.install_row180_ph_g3, {}),
    ):
        scene, iats, patches = bytearray(), {}, []

        def iat(sym, iats=iats):
            return iats.setdefault(sym, 0x10110000 + len(iats) * 8)

        def patch(site, original, target, opcode, patches=patches):
            assert opcode == b'\xe9'
            assert read_pe(site, len(original) // 2).hex() == original, hex(site)
            patches.append(site - _PE)

        install(scene, 0x10100000, iat, patch, read_pe, **kwargs)
        sites[name] = patches
    return sites


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--elf', type=Path, default=_SV_ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--stage-pe', type=Path)
    parser.add_argument('--stock-pe', type=Path, default=_SV_ROOT / 'target/ps5-boot-current/retail.exe')
    args = parser.parse_args()
    read_pe = elf_reader(args.elf.read_bytes())

    sites = installed(read_pe)
    for name in ('g1', 'g2', 'g3'):
        got = set(sites[name])
        assert len(got) == len(sites[name]), f'{name}: a site is patched twice'
        assert got == set(KEPT[name]), (name, sorted(map(hex, got ^ set(KEPT[name]))))
        assert not got & set(REMOVED[name]), name
    removed = sum(map(len, REMOVED.values()))
    kept = sum(map(len, KEPT.values()))
    print(f'installers: {kept} kept sites patched, {removed} removed sites untouched')

    if args.stage_pe:
        stage = pe_reader(args.stage_pe.read_bytes())
        stock = pe_reader(args.stock_pe.read_bytes())
        for name, removed_sites in REMOVED.items():
            for va in removed_sites:
                a, b = stage(va + _PE, 5), stock(va + _PE, 5)
                assert a == b, f'{name} {va:08X} still patched in the stage ({a.hex()} vs {b.hex()})'
        for name, kept_sites in KEPT.items():
            for va in kept_sites:
                assert stage(va + _PE, 1) == b'\xe9', f'{name} {va:08X} not patched in the stage'
        print(f'staged PE {args.stage_pe}: {removed} removed sites stock, {kept} kept sites patched')


if __name__ == '__main__':
    main()
