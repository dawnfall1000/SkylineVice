"""Offline entry windows and both continuations of the world item thunks."""

import argparse
import mmap
from pathlib import Path
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim import attach_ps5_world_items as cut
from installers.prim.attach_ps5_txd_views import _RESTORE
from installers.symbols import ANYPS5_TLS_INDEX_RVA
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes


class WorldItemsTest(unittest.TestCase):
    def test_both_prologues_replay_and_resume_before_first_rip_operand(self):
        base, iat = 0x10000000, 0x11000000
        for va, original in cut.WINDOWS:
            raw = bytes.fromhex(original)
            thunk = cut.entry_thunk(base, va, original, iat)
            self.assertEqual(len(raw), 24)
            at = thunk.index(_RESTORE + raw + b'\xe9') + len(_RESTORE) + len(raw) + 1
            self.assertEqual(base + at + 4 + struct.unpack_from('<i', thunk, at)[0], va + 0x10000 + len(raw))
            at = thunk.index(b'\x83\xf8\x01\x0f\x84') + 5
            handled = at + 4 + struct.unpack_from('<i', thunk, at)[0]
            self.assertEqual(thunk[handled:handled + len(_RESTORE) + 1], _RESTORE + b'\xc3')
            at = thunk.index(bytes.fromhex('65488b0425580000008b0d')) + 11
            self.assertEqual(base + at + 4 + struct.unpack_from('<i', thunk, at)[0], ANYPS5_TLS_INDEX_RVA)
            at = thunk.index(bytes.fromhex('c5f877ff15')) + 5
            self.assertEqual(base + at + 4 + struct.unpack_from('<i', thunk, at)[0], iat)

    def test_validates_all_entries_before_mutating_stage(self):
        self.assertEqual(tuple(va for va, _ in cut.WINDOWS), (0x002E2040, 0x002DD270))
        stock = {va + 0x10000: bytes.fromhex(original) for va, original in (*cut.WINDOWS, cut.MODE_WINDOW)}
        for bad in stock:
            scene, patches = bytearray(b'prefix'), []
            def read(rva, size):
                value = stock[rva][:size]
                return bytes([value[0] ^ 1]) + value[1:] if rva == bad else value
            with self.assertRaises(ValueError):
                cut.install_world_items(scene, 0x10000000, lambda _: 0x11000000, lambda *p: patches.append(p), read)
            self.assertEqual(scene, b'prefix')
            self.assertEqual(patches, [])


def preflight(elf, pe):
    for path, reader in [(elf, lambda b, r, n: elf_bytes(b, r - 0x10000, n)), (pe, pe_bytes)]:
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
            scene, patches = bytearray(), []
            assert cut.install_world_items(scene, 0x10000000, lambda _: 0x11000000,
                                           lambda *p: patches.append(p), lambda r, n: reader(data, r, n)) == 3
            assert [p[0] for p in patches] == [va + 0x10000 for va, _ in (*cut.WINDOWS, cut.MODE_WINDOW)]


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--elf', type=Path)
    parser.add_argument('--pe', type=Path)
    opts, args = parser.parse_known_args()
    if opts.elf or opts.pe:
        if not (opts.elf and opts.pe):
            parser.error('--elf and --pe must be supplied together')
        preflight(opts.elf, opts.pe)
    unittest.main(argv=[sys.argv[0], *args])
