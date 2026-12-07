"""Offline r43-j4 installer attestation. Reads PE/ELF bytes; executes no guest code."""
import argparse
import hashlib
import mmap
from pathlib import Path
import struct
import sys

import capstone
import pefile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'tools/title-startup'))
from installers.frame.attach_ps5_cmd_recorders import EXPORTS, SPAN_ENTRIES, WINDOWS
from installers.sched.attach_ps5_row188_189 import _pe


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('elf', 'stock', 'staged'):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    known = ('8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a',
             'f0936493384d705dced134b125c0ce6ccdefc4cb865a685bf1e18f18c0b8c2c4')
    for path, digest in zip((args.elf, args.stock), known, strict=True):
        with path.open('rb') as f:
            assert hashlib.file_digest(f, 'sha256').hexdigest() == digest, path
    cs = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    cs.detail = True
    with (pefile.PE(str(args.stock), fast_load=True) as stock,
          pefile.PE(str(args.staged), fast_load=True) as staged,
          args.elf.open('rb') as f,
          mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf):
        ph = struct.unpack_from('<Q', elf, 0x20)[0]
        stride, count = struct.unpack_from('<HH', elf, 0x36)
        loads = [struct.unpack_from('<IIQQQQQQ', elf, ph + stride * i) for i in range(count)]

        def verify(va_elf, encoded):
            b = bytes.fromhex(encoded)
            off = next(off + va_elf - va for kind, _, off, va, _, size, _, _ in loads
                       if kind == 1 and va <= va_elf and va_elf + len(b) <= va + size)
            assert elf[off:off + len(b)] == b, (hex(va_elf), elf[off:off + len(b)].hex())
            assert stock.get_data(_pe(va_elf), len(b)) == b, hex(va_elf)

        all_cuts = SPAN_ENTRIES + tuple((a, b) for a, b, _, _ in WINDOWS)
        anchors = ((0x000B4585, 'e806651700'), (0x0022AA90, '554889e54157'),
                   (0x000B46E5, '4c898578ffffff'), (0x011F7771, 'e86acdebfe'),
                   (0x09C7B790, '00000034'))
        for addr, sig in all_cuts + anchors:
            verify(addr, sig)
        for addr, sig in anchors:
            assert staged.get_data(_pe(addr), len(sig) // 2).hex() == sig, hex(addr)
        staged.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_IMPORT']])
        iats = {imp.name: imp.address - staged.OPTIONAL_HEADER.ImageBase
                for dll in staged.DIRECTORY_ENTRY_IMPORT for imp in dll.imports if imp.name in EXPORTS}
        assert set(iats) == set(EXPORTS)
        targets = set()
        for addr, sig in all_cuts:
            rva = _pe(addr)
            raw = staged.get_data(rva, len(sig) // 2)
            assert raw[0] == 0xe9 and raw[5:] == b'\x90' * (len(raw) - 5), hex(addr)
            thunk = rva + 5 + struct.unpack_from('<i', raw, 1)[0]
            assert thunk not in targets
            targets.add(thunk)
            assert staged.get_section_by_rva(thunk).Name.rstrip(b'\0') == b'.svtext'
            instructions = []
            for i in cs.disasm(staged.get_data(thunk, 0x800), thunk):
                instructions.append(i)
                if i.mnemonic == 'ud2':
                    break
            assert instructions[-1].mnemonic == 'ud2'
            calls = [i for i in instructions if i.mnemonic == 'call']
            jumps = [i for i in instructions if i.mnemonic == 'jmp']
            assert len(calls) == len(jumps) == 1, hex(addr)
            is_span = (addr, sig) in SPAN_ENTRIES
            expected_iat = iats[EXPORTS[int(is_span)]]
            assert calls[0].address + calls[0].size + calls[0].operands[0].mem.disp == expected_iat
            assert jumps[0].operands[0].imm == rva + len(raw)
            if is_span:
                assert any(i.mnemonic == 'mov' and i.op_str == 'r8, qword ptr [r11 + 0xc8]' for i in instructions)
                assert any(i.mnemonic == 'mov' and i.op_str == 'qword ptr [r11 + 0x40], rax' for i in instructions)
                assert any(i.mnemonic == 'ret' for i in instructions)
        print(f'{len(all_cuts)} unique detours, {len(anchors)} preserved anchors, {len(iats)} matching IATs')


if __name__ == '__main__':
    main()
