"""C28 publication evidence from ELF and PE; does not launch retail."""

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
import struct
import sys
import unittest

from installers.sched.attach_ps5_row180_c28rec import (
    INCUMBENTS, PE_SHIFT, WINDOWS, IncumbentState, preflight, relative_target,
)
from tests.sched.test_ps5_row180_tailA import ELF, PES, elf_bytes, pe_bytes


class C28RecordTests(unittest.TestCase):
    def test_elf_producer_and_publication(self):
        with ELF.open('rb') as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as img:
            stock = preflight(lambda rva, n: elf_bytes(img, rva - PE_SHIFT, n))
        self.assertEqual(set(stock.values()), {IncumbentState.STOCK})
        for pc, target in (
            (0x03508148, 0x064D9FF0), (0x0382876D, 0x064D9FF0),
            (0x064DA1D0, 0x014C9990),
            (0x061ACF94, 0x0BF20EF0), (0x011F5EEF, 0x0BF20EF0),
        ):
            self.assertEqual(relative_target(pc, bytes.fromhex(WINDOWS[pc])), target)
        self.assertEqual(bytes.fromhex(WINDOWS[0x064DA4E5])[5:], b'\x48\x89\x74\x08\x18')

    def test_pe_windows_and_guard_precedence(self):
        for pe in PES:
            with self.subTest(stage=pe.parent.name), pe.open('rb') as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as img:
                states = preflight(lambda rva, n: pe_bytes(img, rva, n))
                self.assertEqual(set(states), set(INCUMBENTS))
                if pe.parent.name.endswith('boot2'):
                    self.assertIs(states[0x061ACF6B], IncumbentState.DETOURED)
                elif pe == PES[0]:
                    self.assertEqual(set(states.values()), {IncumbentState.STOCK})

    @unittest.skipUnless(sys.platform == 'win32' and C.sizeof(C.c_void_p) == 8, 'Win64 x64 fixture')
    def test_execute_original_encoder_writes_only_fourth_word(self):
        # Win64 args RCX=bank, RDX=root, R8=stock base, R9=slot. RBP points
        # into a scratch frame so the original load at [RBP-88h] is real.
        prefix = bytes.fromhex('5556574881ec90000000488dac24880000004c8904'
                               '244889c84889d64f8d0c89')
        suffix = bytes.fromhex('4881c4900000005f5e5dc3')
        code = prefix + bytes.fromhex(WINDOWS[0x061AD17C]) + suffix
        kernel = C.WinDLL('kernel32', use_last_error=True)
        alloc = kernel.VirtualAlloc
        alloc.argtypes = C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong
        alloc.restype = C.c_void_p
        free = kernel.VirtualFree
        free.argtypes = C.c_void_p, C.c_size_t, C.c_ulong
        free.restype = C.c_int
        address = alloc(None, len(code), 0x3000, 0x40)
        self.assertTrue(address, C.get_last_error())
        try:
            C.memmove(address, code, len(code))
            invoke = C.WINFUNCTYPE(None, C.c_void_p, C.c_void_p, C.c_uint64, C.c_uint64)(address)
            row_count, row_slot = 0x23, 3
            base, descriptor_offset = 0x11220000, 0x1350
            aux, root, bank = C.create_string_buffer(0x20), C.create_string_buffer(0x30), C.create_string_buffer(0x80)
            struct.pack_into('<Q', aux, 0x18, base + descriptor_offset)
            struct.pack_into('<Q', root, 0x28, C.addressof(aux))
            struct.pack_into('<I', root, 0x08, row_count)
            C.memset(bank, 0x5a, len(bank))
            expected = bytearray(bank.raw)
            struct.pack_into('<I', expected, 0x14 * row_slot + 0x0c, (row_count << 20) | (descriptor_offset >> 4))
            invoke(bank, root, base, row_slot)
            self.assertEqual(bank.raw, expected)
        finally:
            self.assertTrue(free(address, 0, 0x8000))

    def test_every_candidate_window_rejects_mutation(self):
        evidence = {va + PE_SHIFT: bytes.fromhex(code) for va, code in (WINDOWS | INCUMBENTS).items()}
        for va, code in WINDOWS.items():
            for i in range(len(code) // 2):
                def corrupt(rva, size):
                    original = evidence[rva][:size]
                    if rva != va + PE_SHIFT:
                        return original
                    mutated = bytearray(original)
                    mutated[i] ^= 0x80
                    return bytes(mutated)
                with self.subTest(site=hex(va), offset=i), self.assertRaisesRegex(ValueError, f'{va:08X}'):
                    preflight(corrupt)


if __name__ == '__main__':
    unittest.main(verbosity=2)
