"""Byte preflight and executable x64 fixture; does not launch retail."""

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


import ctypes as C
import mmap
from pathlib import Path
import struct
import unittest

from installers.sched.attach_ps5_row180_tailA import CUTS, WITNESSES, EXPORTS, install_row180_tail_a

ROOT = _SV_ROOT
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
PES = [ROOT / 'target' / stage / 'retail.exe' for stage in (
    'ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe',
    'ps5-boot-native-menu-prim-boot2',
)]
SHIFT = 0x10000
CODE = 0x07100000
IAT = CODE + 0x10000
ENTRY = IAT + 0x2000


def pe_bytes(image, rva, size):
    off, = struct.unpack_from('<I', image, 0x3c)
    sections, = struct.unpack_from('<H', image, off + 6)
    optional, = struct.unpack_from('<H', image, off + 20)
    start = off + 24 + optional
    for n in range(sections):
        _, va, raw_size, raw = struct.unpack_from('<4I', image, start + n * 40 + 8)
        if va <= rva <= va + raw_size - size:
            return bytes(image[raw + rva - va:raw + rva - va + size])
    raise ValueError(f'not file-backed: {rva:#x}')


def elf_bytes(image, va, size):
    phoff, = struct.unpack_from('<Q', image, 32)
    entsize, count = struct.unpack_from('<HH', image, 54)
    for i in range(count):
        kind, _, offset, vaddr, _, filesz = struct.unpack_from('<IIQQQQ', image, phoff + entsize * i)
        if kind == 1 and vaddr <= va <= vaddr + filesz - size:
            return bytes(image[offset + va - vaddr:offset + va - vaddr + size])
    raise ValueError(f'not file-backed: {va:#x}')


def emit(read):
    fragments, jumps = bytearray(), {}
    def retarget(rva, expected, target, opcode):
        assert opcode == b'\xe9' and rva not in jumps
        jumps[rva] = opcode + struct.pack('<i', target - rva - 5) + b'\x90' * (len(expected)//2 - 5)
    install_row180_tail_a(fragments, CODE, lambda name: IAT + 8 * EXPORTS.index(name), retarget, read)
    return fragments, jumps


class TailA(unittest.TestCase):
    def test_patch_windows(self):
        with ELF.open('rb') as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as img:
            for site, data in (CUTS | WITNESSES).items():
                self.assertEqual(elf_bytes(img, site, len(data)//2).hex(), data, hex(site))
        for path in PES:
            with self.subTest(path=path), path.open('rb') as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as img:
                code, jumps = emit(lambda rva, size: pe_bytes(img, rva, size))
                self.assertEqual(set(jumps), {SHIFT + x for x in CUTS})
                self.assertTrue(code)
                with self.assertRaisesRegex(ValueError, '0382848B'):
                    emit(lambda rva, size: bytes(size) if rva == 0x0382848B + SHIFT else pe_bytes(img, rva, size))

    def test_machine_continuations(self):
        kern = C.WinDLL('kernel32', use_last_error=True)
        va = kern.VirtualAlloc
        va.argtypes, va.restype = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong), C.c_void_p
        vf = kern.VirtualFree
        vf.argtypes, vf.restype = (C.c_void_p, C.c_size_t, C.c_ulong), C.c_int
        base = va(None, 0x0d710000, 0x2000, 0x01)
        self.assertTrue(base, C.get_last_error())
        def put(rva, data):
            first = (base + rva) & ~4095
            size = base + rva + len(data) - first
            self.assertEqual(va(first, size, 0x1000, 0x40), first)
            C.memmove(base + rva, bytes(data), len(data))
        def imm(n):
            return struct.pack('<Q', n)
        def stock(code):
            return bytes.fromhex(code)
        image = {site + SHIFT: bytes.fromhex(value) for site,value in (CUTS | WITNESSES).items()}
        code, jumps = emit(lambda rva,size: image[rva][:size])
        try:
            put(CODE, code)
            for rva, jump in jumps.items():
                put(rva, jump)
            # Stand-in continuation: the guest stack retains the original stack
            # arguments; RAX is the exact stock or null constructor result.
            seed = 0x0382848B + SHIFT
            put(seed + 5, stock('4883c4185e5fc3'))
            # Stock callee inspects its synthetic return word AND outgoing arg0
            # AND original RDI, returning the bitwise XOR of those three words.
            put(0x014C9990 + SHIFT, stock('488b042448334424084831f8c3'))
            # Win64 -> artificial guest callsite (JMP, not CALL).
            wrapper = stock('57564883ec1848bf')+imm(0x1234)+stock('48c704247856000048b8')+imm(base+seed)+stock('ffe0')
            put(ENTRY, wrapper)
            stub = IAT + 0x1000
            put(IAT, imm(base + stub) + imm(base + stub + 0x20))
            call = C.WINFUNCTYPE(C.c_uint64)(base + ENTRY)
            for status, value in ((0, (base + seed + 5) ^ 0x1234 ^ 0x5678), (1, 0), (3, 0)):
                put(stub, b'\xb8' + struct.pack('<I', status) + b'\xc3')
                self.assertEqual(call(), value)
            # Execute relocated stock null predicate and native pre-existing
            # generation continuation. No pointer is stored in the title cell.
            branch = 0x038283BF + SHIFT
            put(0x0D6FF2C8 + SHIFT, bytes(8))
            put(branch + 8, image[branch + 8] + stock('b8aa0000005e5fc3'))
            put(0x0382849B + SHIFT, stock('b8bb0000005e5fc3'))
            put(ENTRY, stock('575648b8')+imm(base+branch)+stock('ffe0'))
            for status, expected in ((0, 0xaa), (1, 0xbb)):
                put(stub + 0x20, b'\xb8' + struct.pack('<I', status) + b'\xc3')
                self.assertEqual(call(), expected)
        finally:
            self.assertTrue(vf(base, 0, 0x8000))


if __name__ == '__main__':
    unittest.main(verbosity=2)
