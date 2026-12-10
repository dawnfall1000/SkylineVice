"""GPU-free checks for the direct-edge PE census: py -3.12 -B -m unittest discover -s tools/census -p test_boundary_coverage.py"""

import struct
import unittest
from unittest.mock import Mock

from boundary_coverage import SHIFT, inside_console_storage_cut, reader


class BoundaryCoverageTests(unittest.TestCase):
    def setUp(self):
        self.site = 0x002F2164 + SHIFT
        self.rejoin = 0x002F2196 + SHIFT
        self.thunk = 0x100A0000
        self.window = bytes.fromhex("4889f0482b0522cc0c0e")
        self.join = bytes.fromhex("4889dfe892040000")

    def reljmp(self, at, target):
        return b"\xe9" + struct.pack("<i", target - at - 5)

    def proof(self, *, stock=True, staged=True, rejoin=True, section=b".svtext"):
        jump = self.reljmp(self.site, self.thunk) + b"\x90" * 5
        base = {self.site: self.window if stock else b"\x00" * 10, self.rejoin: self.join}
        stage = {self.site: jump if staged else self.window, self.rejoin: self.join if rejoin else b"", self.thunk: b"\x55"}
        return inside_console_storage_cut(
            0x002F20C0, lambda at, n: base.get(at, b"")[:n],
            lambda at, n: stage.get(at, b"")[:n], Mock(return_value=section),
        )

    def test_requires_exact_stock_window_and_staged_svtext_detour(self):
        self.assertTrue(self.proof())
        for case in ({"stock": False}, {"staged": False}, {"rejoin": False}, {"section": b".elf0"}):
            with self.subTest(case=case):
                self.assertFalse(self.proof(**case))

    def test_file_backed_read_cannot_cross_raw_section_end(self):
        pe = bytearray(256)
        struct.pack_into("<I", pe, 0x3C, 64)
        struct.pack_into("<H", pe, 70, 1)
        struct.pack_into("<8sIIII", pe, 88, b".elf0", 12, 0x1000, 4, 192)
        pe[192:200] = b"ABCDjunk"
        read = reader(pe)
        self.assertEqual(read(0x1000, 4), b"ABCD")
        self.assertEqual(read(0x1003, 2), b"")
        self.assertEqual(read(0x1004, 1), b"")
