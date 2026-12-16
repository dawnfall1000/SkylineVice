"""GPU-free checks of the shared weathering tile access entry and its SysV bridge."""
from pathlib import Path
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
try:
    from installers.sched.attach_ps5_weathering_tile_access import install_weathering_tile_access
finally:
    del sys.path[0]


SITE = 0x062FDC60 + 0x10000
WEAK = 0x0A3E9CC0 + 0x10000
BASE = 0x10000000
IAT = 0x0FF03000


class WeatheringTileAccessTests(unittest.TestCase):
    def setUp(self):
        self.windows = {SITE: bytes.fromhex("554889e54156"), WEAK: bytes(8)}
        self.code = bytearray(b"prior")
        self.patches = []
        self.imports = []

    def install(self):
        def iat(name):
            self.imports.append(name)
            return IAT

        return install_weathering_tile_access(
            self.code, BASE, iat, lambda *args: self.patches.append(args),
            lambda at, n: self.windows[at][:n],
        )

    def test_classifier_arguments_alignment_and_return_or_trap(self):
        self.assertEqual(self.install(), 1)
        start = BASE + len(b"prior")
        self.assertEqual(self.patches, [(SITE, "554889e54156", start, b"\xe9")])
        self.assertEqual(self.imports, [b"skylinevice_weathering_classifier"])
        self.assertTrue(self.code.startswith(b"prior"))
        code = self.code[len(b"prior"):]

        def destination(end):
            return start + end + struct.unpack_from("<i", code, end - 4)[0]

        self.assertEqual(code[:3], bytes.fromhex("488d3d"))
        self.assertEqual(destination(7), 0)
        self.assertEqual(code[7:10], bytes.fromhex("488d35"))
        self.assertEqual(destination(14), SITE)
        self.assertEqual(code[14:22], bytes.fromhex("31d24883ec08ff15"))
        self.assertEqual(destination(26), IAT)
        self.assertEqual(code[26:], bytes.fromhex("4883c40883f80174020f0bc3"))

    def test_changed_or_short_entry_and_callback_fail_before_retarget(self):
        for at, original in self.windows.items():
            for i in range(len(original) + 1):
                with self.subTest(at=hex(at), offset=i):
                    self.windows[at] = (original[:-1] if i == len(original) else
                                        original[:i] + bytes([original[i] ^ 1]) + original[i+1:])
                    with self.assertRaises(ValueError):
                        self.install()
                    self.assertEqual(self.code, b"prior")
                    self.assertFalse(self.imports)
                    self.assertFalse(self.patches)
            self.windows[at] = original


if __name__ == "__main__":
    unittest.main()
