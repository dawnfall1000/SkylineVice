#!/usr/bin/env python3
"""Check the r51-s10 witness and pad routing against an armed PE without running it."""
from __future__ import annotations

import argparse
import struct
from pathlib import Path

from r25_witness_gen import Elf, Pe, PE_DELTA

PUMP = 0x040C1BE0
PUMP_PROLOGUE = bytes.fromhex('554889e54157')
PUMP_CALLERS = (
    0x03BB5F86, 0x03BB60C4, 0x06F6841B, 0x08BD1035,
    0x08BD42AC, 0x08BD42DC, 0x08BD449A, 0x08BD44CA,
    0x08BD4681, 0x08BD46B1, 0x08BD4868, 0x08BD4898,
)
PAD_CALL = 0x084123FD
PAD_AUX = (
    (0x084125F5, 0x08F673A0, b'sv_input_pad_get_controller_information'),
    (0x0841260B, 0x08F673B0, b'sv_input_pad_is_remote'),
)
PAD_RETURN = 0x08412402
PAD_PACK = 0x0841262B
PAD_STORE = 0x0841265D
WITNESS = 0x08412660


def require(ok: bool, message: str) -> None:
    if not ok:
        raise SystemExit(message)


def target(image: Pe | Elf, addr: int, opcode: bytes) -> int:
    size = len(opcode) + 4
    code = image.read(addr, size)
    if code is None or not code.startswith(opcode):
        raise SystemExit(f'expected opcode {opcode.hex()} at {addr:#010x}, got {code!r}')
    return addr + size + struct.unpack_from('<i', code, len(opcode))[0]


def check_import(pe: Pe, iat: int, name: bytes) -> None:
    cell = pe.read(iat, 8)
    if cell is None:
        raise SystemExit(f'unmapped IAT at {iat:#010x}')
    hint_name, = struct.unpack('<Q', cell)
    require(pe.read(hint_name + 2, len(name) + 1) == name + b'\0',
            f'IAT {iat:#010x} does not name {name!r}')


def preflight(elf_path: Path, pe_path: Path) -> None:
    elf = Elf(elf_path)
    require(elf.read(PUMP, 6) == PUMP_PROLOGUE, 'stock pump prologue mismatch')
    require(target(elf, PAD_CALL, b'\xe8') == 0x08F67390, 'stock pad call mismatch')
    for site, stub, _ in PAD_AUX:
        require(target(elf, site, b'\xe8') == stub, f'stock pad aux call mismatch: {site:#x}')
    for site in PUMP_CALLERS:
        require(target(elf, site, b'\xe8') == PUMP, f'stock pump caller mismatch: {site:#x}')
    # Cover all stock branches from the retargeted call's return to the witness.
    publication = elf.read(PAD_RETURN, WITNESS + 7 - PAD_RETURN)
    expected_pack = bytes.fromhex(
        '8b8560ffffff0fb74b3289c2c1e11083e202c1e20809ca89c125fcff0000'
        '66c1c008c1e90c81e1000100000fb7c009c809d0894330')
    require(elf.read(PAD_PACK, len(expected_pack)) == expected_pack, 'stock pad pack/store mismatch')
    require(elf.read(WITNESS, 7) == bytes.fromhex('0fb68568ffffff'), 'stock witness boundary mismatch')
    require(elf.read(0x08412E04, 3) == bytes.fromhex('8b4330'), 'stock pad reader mismatch')
    del elf

    pe = Pe(pe_path)
    pump = PUMP + PE_DELTA
    for site in PUMP_CALLERS:
        require(target(pe, site + PE_DELTA, b'\xe8') == pump, f'PE pump caller mismatch: {site:#x}')
    thunk = target(pe, pump, b'\xe9')
    require(pe.read(pump + 5, 1) == b'\x90', 'PE pump entry does not cover exactly the prologue')
    require(pe.read(thunk, 4) == bytes.fromhex('4883ec08'), 'PE pump call alignment mismatch')
    pump_iat = target(pe, thunk + 4, b'\xff\x15')
    check_import(pe, pump_iat, b'skylinevice_pump_startup_output')
    require(pe.read(thunk + 10, 10) == bytes.fromhex('4883c408') + PUMP_PROLOGUE,
            'PE pump stack/prologue replay mismatch')
    require(target(pe, thunk + 20, b'\xe9') == pump + 6, 'PE pump continuation mismatch')

    pad = target(pe, PAD_CALL + PE_DELTA, b'\xe8')
    check_import(pe, target(pe, pad, b'\xff\x25'), b'sv_input_pad_read_state')
    staged = pe.read(PAD_RETURN + PE_DELTA, WITNESS + 7 - PAD_RETURN)
    if publication is None or staged is None:
        raise SystemExit('unmapped pad publication window')
    cursor = 0
    for site, _, name in PAD_AUX:
        read_thunk = target(pe, site + PE_DELTA, b'\xe8')
        check_import(pe, target(pe, read_thunk, b'\xff\x25'), name)
        off = site - PAD_RETURN
        require(staged[cursor:off] == publication[cursor:off], f'PE pad code differs before {site:#x}')
        cursor = off + 5
    require(staged[cursor:] == publication[cursor:],
            'PE pad branch/pack/store/witness window differs from original ELF')
    require(pe.read(0x08412E04 + PE_DELTA, 3) == bytes.fromhex('8b4330'), 'PE pad reader mismatch')

    script = Path(__file__).with_name('r51-s10-pad-engine-witness.cdb').read_text(encoding='ascii')
    require(f'bp9510 retail+0x{WITNESS + PE_DELTA:08x}' in script
            and f'wo(retail+0x{PAD_STORE + PE_DELTA:08x}) = 0x4389' in script
            and f'dwo(retail+0x{WITNESS + PE_DELTA:08x}) = 0x6885b60f' in script,
            'CDB breakpoint/byte guards differ from the checked PE mapping')
    print(f'{pe_path}: {len(PUMP_CALLERS)} shared pump callers -> thunk {thunk:#010x} '
          f'-> IAT {pump_iat:#010x}; live pad call -> native tail stub {pad:#010x}; '
          f'post-store witness PE RVA {WITNESS + PE_DELTA:#010x} is unpatched')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('elf', type=Path)
    parser.add_argument('pe', type=Path)
    args = parser.parse_args()
    preflight(args.elf, args.pe)
