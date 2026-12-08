"""Engine startup slot table (shell cell 0B10CAD8): stock factory, refresh, readers, retire.

GPU-free. Literals below are the original ELF bytes, written out independently of
the installers.

1. The ELF still holds those bytes (identity of the build).
2. ``install_prim_misc`` on the ELF patches exactly one new site of this table,
   ``05C74B2A`` (the refresh memcpy): the thunk runs the original ``call memcpy``
   first, then ``skylinevice_prim_misc_refresh_backing(image, [rbp-20h] lane,
   [rbp-50h] destination)``, traps only on status 2 and resumes at ``05C74B2F``.
   Any damaged anchor byte is rejected.
3. With ``--stage retail.exe`` (default: the r199 stage if present) the staged PE
   keeps the six formerly retargeted sites stock and carries the refresh cut.

    py -3.12 tools/title-startup/tests/prim/test_ps5_startup_slot_table.py [--elf eboot.elf] [--stage retail.exe]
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

import installers.prim.attach_ps5_prim_misc as misc
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE

_PE = 0x10000

# Formerly retargeted by the dedicated owner; now stock (ELF VA, original bytes).
STOCK_SITES = (
    (0x05C5B544, "bf40000000"),        # mov edi,40h: shell allocation size
    (0x05C74B06, "488b3dcb7f4905"),    # mov rdi,[0B10CAD8] before call 0133E600
    (0x0092B6CA, "488b1d07147e0a"),    # reader: mov rbx,[0B10CAD8]
    (0x011E1B13, "488b1dbeaff209"),    # reader: mov rbx,[0B10CAD8]
    (0x06405AA1, "4c8b353070d004"),    # reader: mov r14,[0B10CAD8]
    (0x060385BB, "488b1d16450d05"),    # retire: mov rbx,[0B10CAD8]
)
# Stock and never patched by this table's owners (the shared 02F3FC79 cut is inside 02F3FB60).
UNTOUCHED = (
    (0x05C5B5A7, "e8b4452efd"),        # call 02F3FB60
    (0x05C5B5DE, "488d3d0b154b05"),    # unlock 0B10CAF0
    (0x05C74B0D, "e8ee9a6cfb"),        # call 0133E600
    (0x05C74B2F, "488b03483b45f0"),    # refresh continuation
)
REFRESH = (0x05C74B2A, "e8112d2f03")   # call memcpy (08F67840)
MEMCPY = 0x08F67840
RESUME = 0x05C74B2F
ARGS = bytes.fromhex("488b75e0488b55b0")  # rsi = [rbp-20h], rdx = [rbp-50h]
SHELL = 0x0B10CAD8


def elf_reader(data):
    phoff, = struct.unpack_from('<Q', data, 32)
    entsize, count = struct.unpack_from('<HH', data, 54)
    loads = [struct.unpack_from('<IIQQQQ', data, phoff + entsize * i) for i in range(count)]

    def read_va(va, size):
        for kind, _, offset, start, _, filesz in loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return bytes(data[offset + va - start:offset + va - start + size])
        raise ValueError(f'not file-backed: {va:#x}')

    return read_va


def pe_reader(data):
    peoff, = struct.unpack_from('<I', data, 0x3c)
    count, = struct.unpack_from('<H', data, peoff + 6)
    opt, = struct.unpack_from('<H', data, peoff + 20)
    sections = [struct.unpack_from('<8sIIII', data, peoff + 24 + opt + 40 * i) for i in range(count)]

    def read_rva(rva, size):
        for _, _vs, start, filesz, offset in sections:
            if start <= rva and rva + size <= start + filesz:
                return bytes(data[offset + rva - start:offset + rva - start + size])
        raise ValueError(f'not file-backed: {rva:#x}')

    return read_rva


def rel_target(code, at, base, opcode_len=1):
    disp, = struct.unpack_from('<i', code, at + opcode_len)
    return base + at + opcode_len + 4 + disp


def check_elf(read_va):
    for va, raw in STOCK_SITES + UNTOUCHED + (REFRESH,):
        assert read_va(va, len(raw) // 2).hex() == raw, f'ELF differs at {va:#x}'
    # The six sites all address the shell cell through their RIP-relative operand.
    for va, raw in STOCK_SITES[1:]:
        disp, = struct.unpack_from('<i', bytes.fromhex(raw), 3)
        assert va + 7 + disp == SHELL, f'{va:#x} does not load 0B10CAD8'
    disp, = struct.unpack_from('<i', bytes.fromhex(REFRESH[1]), 1)
    assert REFRESH[0] + 5 + disp == MEMCPY


def install(read_pe):
    scene, iats, patches = bytearray(), {}, {}
    scene_rva, iat_rva = 0x10100000, 0x10110000

    def iat(name):
        return iats.setdefault(name, iat_rva + len(iats) * 8)

    def patch(site, original, target, opcode):
        assert site not in patches and opcode == b'\xe9'
        assert read_pe(site, len(original) // 2).hex() == original
        patches[site] = (target, original)

    misc.install_prim_misc(scene, scene_rva, iat, patch, read_pe)
    return scene, scene_rva, iats, patches


def check_thunk(code, base, start, refresh_iat=None):
    """Thunk at `start`: _SAVE, restore, call memcpy, _SAVE, args, image, call, cmp/ja, restore, jmp."""
    at = start - base
    assert code[at:at + len(_SAVE)] == _SAVE, 'thunk starts with the register save'
    assert code[at + len(_SAVE):at + len(_SAVE) + len(_RESTORE)] == _RESTORE, 'original registers for the copy'
    call = at + len(_SAVE) + len(_RESTORE)
    assert code[call] == 0xe8 and rel_target(code, call, base) == MEMCPY + _PE, 'original memcpy runs first'
    after = call + 5
    assert code[after:after + len(_SAVE)] == _SAVE, 'registers saved after the stock copy'
    args = after + len(_SAVE)
    assert code[args:args + len(ARGS)] == ARGS, 'lane = [rbp-20h], destination = [rbp-50h]'
    lea = args + len(ARGS)
    assert code[lea:lea + 3] == bytes.fromhex('488d3d') and rel_target(code, lea, base, 3) == 0, 'RDI = image'
    ff15 = lea + 7 + 3  # vzeroupper
    assert code[lea + 7:ff15 + 2] == bytes.fromhex('c5f877ff15'), 'vzeroupper; call [iat]'
    if refresh_iat is not None:
        assert rel_target(code, ff15, base, 2) == refresh_iat
    status = ff15 + 6
    assert code[status:status + 5] == bytes.fromhex('83f8010f87'), 'cmp eax,1; ja reject'
    reject = rel_target(code, status + 3, base, 2) - base
    assert code[reject:reject + len(_RESTORE) + 2] == _RESTORE + b'\x0f\x0b', 'reject restores and traps'
    tail = status + 9
    assert code[tail:tail + len(_RESTORE)] == _RESTORE, 'restore before resuming'
    jmp = tail + len(_RESTORE)
    assert code[jmp] == 0xe9 and rel_target(code, jmp, base) == RESUME + _PE, 'resume at 05C74B2F'
    assert jmp + 5 == reject, 'the reject arm directly follows the resume jump'


def run_synthetic(read_va):
    def read_pe(rva, size):
        return read_va(rva - _PE, size)

    scene, base, iats, patches = install(read_pe)
    assert REFRESH[0] + _PE in patches, 'refresh cut missing'
    for va, _ in STOCK_SITES + UNTOUCHED:
        assert va + _PE not in patches, f'{va:#x} must stay stock'
    assert misc.REFRESH_BACKING_EXPORT in iats
    check_thunk(bytes(scene), base, patches[REFRESH[0] + _PE][0], iats[misc.REFRESH_BACKING_EXPORT])

    # Every damaged byte of the cut window and its anchors is rejected.
    windows = (REFRESH,) + tuple(misc._SLOT_REFRESH_ANCHORS)
    for va, raw in windows:
        for delta in range(len(raw) // 2):
            def damaged(rva, size, va=va, delta=delta):
                good = read_pe(rva, size)
                at = va + _PE + delta - rva
                if 0 <= at < size:
                    good = good[:at] + bytes((good[at] ^ 1,)) + good[at + 1:]
                return good
            try:
                install(damaged)
            except ValueError:
                continue
            raise AssertionError(f'damaged byte accepted at {va:#x}+{delta}')
    return len(patches), sum(len(raw) // 2 for _, raw in windows)


def run_stage(read_rva):
    for va, raw in STOCK_SITES + UNTOUCHED:
        got = read_rva(va + _PE, len(raw) // 2).hex()
        assert got == raw, f'staged PE retargets {va:#x}: {got} != {raw}'
    site = REFRESH[0] + _PE
    head = read_rva(site, 5)
    assert head[0] == 0xe9, f'staged PE lacks the refresh cut at 05C74B2A: {head.hex()}'
    thunk = rel_target(head, 0, site)
    window = 0x800
    code = read_rva(thunk, window)
    check_thunk(code, thunk, thunk)
    return thunk


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    elf = next((p for p in (_SV_ROOT / '_decomp/ps5-retail/eboot.elf',
                            Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')) if p.is_file()),
               _SV_ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--elf', type=Path, default=elf)
    parser.add_argument('--stage', type=Path,
                        default=Path('D:/SkylineVice/target/wk-r199-slottable/stage/retail.exe'))
    args = parser.parse_args()
    read_va = elf_reader(args.elf.read_bytes())
    check_elf(read_va)
    cuts, anchored = run_synthetic(read_va)
    print(f'startup slot table: ELF literals ok; prim_misc installs {cuts} cuts incl. 05C74B2A, '
          f'{len(STOCK_SITES) + len(UNTOUCHED)} sites stock, {anchored} anchor bytes damage-checked')
    if args.stage.is_file():
        thunk = run_stage(pe_reader(args.stage.read_bytes()))
        print(f'staged PE {args.stage}: 6 former retargets stock, refresh cut -> thunk {thunk:#x}')
    else:
        print(f'no staged PE at {args.stage}; stage check skipped')


if __name__ == '__main__':
    main()
