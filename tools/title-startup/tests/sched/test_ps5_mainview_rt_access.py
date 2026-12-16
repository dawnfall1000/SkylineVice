"""Check the isolated MainView RT access call and its SysV bridge."""
from pathlib import Path
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
try:
    from installers.sched.attach_ps5_mainview_rt_access import install_mainview_rt_access
finally:
    del sys.path[0]


SITE = 0x0369F89D + 0x10000
TARGET = 0x064137D0 + 0x10000
WEAK = 0x0A3E9CC0 + 0x10000
BASE = 0x10000000
IAT = 0x0FF03000


class MainViewRtAccessTests(unittest.TestCase):
    def setUp(self):
        self.windows = {
            SITE: bytes.fromhex("e82e3fd702"),
            TARGET: bytes.fromhex("554889e54157"),
            WEAK: bytes(8),
        }
        self.code = bytearray(b"prior")
        self.patches = []
        self.imports = []

    def install(self):
        def iat(name):
            self.imports.append(name)
            return IAT

        return install_mainview_rt_access(
            self.code, BASE, iat, lambda *args: self.patches.append(args),
            lambda at, n: self.windows[at][:n],
        )

    def test_only_mainview_call_retargeted_with_aligned_bridge_and_status_check(self):
        self.assertEqual(self.install(), 1)
        start = BASE + len(b"prior")
        self.assertEqual(self.patches, [(SITE, "e82e3fd702", start, b"\xe8")])
        self.assertEqual(self.imports, [b"skylinevice_mainview_rt_access"])
        self.assertTrue(self.code.startswith(b"prior"))
        code = self.code[len(b"prior"):]

        def destination(end):
            return start + end + struct.unpack_from("<i", code, end - 4)[0]

        self.assertEqual(code[:3], bytes.fromhex("488d3d"))
        self.assertEqual(destination(7), 0)
        self.assertEqual(code[7:13], bytes.fromhex("4883ec08ff15"))
        self.assertEqual(destination(17), IAT)
        self.assertEqual(code[17:], bytes.fromhex("4883c40883f80174020f0bc3"))

    def test_changed_or_short_call_target_or_weak_cell_rejected_before_patch(self):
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
