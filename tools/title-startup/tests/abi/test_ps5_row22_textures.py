"""Check the shared row 22 publisher cut without a title image or GPU."""

import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.abi import attach_ps5_arena as arena


class Row22Textures(unittest.TestCase):
    def setUp(self):
        self.entry = 0x02359720
        self.windows = {self.entry: bytes.fromhex("554889e55350")}
        for caller in (0x02359709, 0x02359ED2):
            self.windows[caller] = b"\xe8" + struct.pack("<i", self.entry - caller - 5)
        self.base = 0x10000000
        self.iat = 0x0FF05000
        self.prefix = b"existing thunks"
        self.code = bytearray(self.prefix)
        self.cuts = []

    def install(self):
        def lookup(name):
            self.assertEqual(name, b"skylinevice_bind_row22_textures")
            return self.iat

        arena._install_row22_textures(
            self.code, self.base, lookup, lambda *args: self.cuts.append(args),
            lambda addr, size: self.windows[addr][:size],
        )

    def test_append_whole_entry_with_aligned_native_call_and_checked_return(self):
        self.install()
        thunk = self.base + len(self.prefix)
        self.assertEqual(self.cuts, [(self.entry, "554889e55350", thunk, b"\xe9")])
        self.assertEqual(self.code[:len(self.prefix)], self.prefix)
        code = self.code[len(self.prefix):]
        self.assertEqual(code[:3], b"\x48\x8d\x3d")
        self.assertEqual(thunk + 7 + struct.unpack_from("<i", code, 3)[0], 0)
        self.assertEqual(code[7:13], bytes.fromhex("4883ec08ff15"))
        self.assertEqual(thunk + 17 + struct.unpack_from("<i", code, 13)[0], self.iat)
        self.assertEqual(code[17:], bytes.fromhex("4883c40883f80174020f0bc3"))

    def test_rejects_changed_entry_or_either_caller_before_installing(self):
        for rva, original in self.windows.items():
            with self.subTest(rva=hex(rva)):
                self.windows[rva] = original[:-1] + bytes([original[-1] ^ 1])
                with self.assertRaisesRegex(ValueError, hex(rva)):
                    self.install()
                self.assertEqual(self.code, self.prefix)
                self.assertEqual(self.cuts, [])
                self.windows[rva] = original
