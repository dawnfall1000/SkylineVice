"""Verify the second entry into the default geometry load pair without a boot."""
from contextlib import ExitStack
import mmap
from pathlib import Path
import struct
import sys
import unittest

START = Path(__file__).resolve().parents[2]
if str(START) not in sys.path:
    sys.path.insert(0, str(START))

from installers.sched import attach_ps5_row188_189 as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers


class AlternateEntry(unittest.TestCase):
    def setUp(self):
        stack = ExitStack()
        self.addCleanup(stack.close)

        def mapped(path):
            file = stack.enter_context((START.parents[1] / path).open("rb"))
            return stack.enter_context(mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ))

        self.sources = readers(mapped("_decomp/ps5-retail/eboot.elf"),
                               mapped("target/ps5-boot-current/retail.exe"))
        self.anchor = edge._pe(0x00B8613C)
        self.alternate = edge._pe(0x00B874A5)
        self.base = 0x10010000

    def install(self, read):
        self.scene = bytearray(b"prefix")
        self.patches = {}

        def patch(site, original, entry, opcode):
            self.assertNotIn(site, self.patches)
            self.patches[site] = original, entry, opcode

        edge.install_row188_189(self.scene, self.base, lambda _: 0x10020000, patch, read)

    def test_alternate_replays_only_second_load(self):
        for read in self.sources:
            with self.subTest(source=read.__name__):
                self.install(read)
                stock, guard, opcode = self.patches[self.anchor]
                self.assertEqual((stock, opcode), ("488b11488b0f", b"\xe9"))
                self.assertTrue(self.scene[guard - self.base:].startswith(edge._SAVE))
                original, entry, opcode = self.patches[self.alternate]
                self.assertEqual((original, opcode), ("e995ecffff", b"\xe9"))
                old_disp, = struct.unpack_from("<i", bytes.fromhex(original), 1)
                self.assertEqual(self.alternate + 5 + old_disp, self.anchor + 3)
                offset = entry - self.base
                self.assertEqual(self.scene[offset:offset+4], bytes.fromhex("488b0fe9"))
                displacement, = struct.unpack_from("<i", self.scene, offset + 4)
                self.assertEqual(entry + 8 + displacement, self.anchor + 6)

    def test_changed_alternate_rejects_before_publishing(self):
        read = self.sources[1]
        for index in range(5):
            def damaged(site, size):
                data = bytearray(read(site, size))
                if site == self.alternate:
                    data[index] ^= 1
                return bytes(data)
            with self.subTest(byte=index):
                with self.assertRaisesRegex(ValueError, f"PE {self.alternate:#x}"):
                    self.install(damaged)
                self.assertEqual(self.scene, b"prefix")
                self.assertFalse(self.patches)


if __name__ == "__main__":
    unittest.main()
