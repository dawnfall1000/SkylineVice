"""GPU-free checks for the stock camera teardown and AA backing calls."""

import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.abi import attach_ps5_arena as arena


class SharedCleanupCalls(unittest.TestCase):
    def setUp(self):
        # Independent retail PE RVAs and original caller instructions.
        self.windows = {
            0x084F584C: bytes.fromhex("488d3d4dabee05"),
            0x084F585E: bytes.fromhex("e82d6de2fa"),
            0x062C7290: bytes.fromhex("e87b0b91fb"),
            0x062C7488: bytes.fromhex("e8830991fb"),
        }
        self.code = range(0x10000000, 0x10001000)
        cuts = (0x0331C590, 0x0331C5BA, 0x00302630, 0x01BD7E10, 0x01BD7EFE,
                0x01BDBAB0, 0x01BDB3A0, 0x01BDADB0, 0x01BD71C0, 0x01BD9780)
        self.installed = {rva: self.code.start + i * 0x40 for i, rva in enumerate(cuts)}
        for rva, target in self.installed.items():
            self.windows[rva] = self.jump(rva, target)

    @staticmethod
    def jump(rva, target):
        return b"\xe9" + struct.pack("<i", target - rva - 5)

    def verify(self):
        def read(rva, size):
            return self.windows[rva][:size]

        arena._verify_shared_owners(read, arena._CAMERA_ANCHORS, arena._CAMERA_CUTS,
                                    self.installed, self.code)
        arena._verify_shared_owners(read, arena._AA_ANCHORS, arena._AA_CUTS,
                                    self.installed, self.code)

    def test_preserves_stock_calls_and_loader(self):
        original = self.windows.copy()
        self.verify()
        self.assertEqual(self.windows, original)

    def test_rejects_drift_at_every_caller_and_cut(self):
        for rva, raw in self.windows.items():
            with self.subTest(rva=hex(rva)):
                self.windows[rva] = raw[:-1] + bytes([raw[-1] ^ 1])
                with self.assertRaisesRegex(ValueError, hex(rva)):
                    self.verify()
                self.windows[rva] = raw

    def test_rejects_missing_or_redirected_cut(self):
        for rva, target in self.installed.items():
            with self.subTest(rva=hex(rva)):
                original = self.windows[rva]
                self.windows[rva] = b"\x55\x48\x89\xe5\x41"
                with self.assertRaisesRegex(ValueError, "Missing shared owner JMP"):
                    self.verify()
                self.windows[rva] = self.jump(rva, target ^ 0x40)
                with self.assertRaisesRegex(ValueError, "Unexpected shared owner JMP"):
                    self.verify()
                self.windows[rva] = original

    def test_rejects_jump_without_installer_or_emitted_code(self):
        rva = 0x01BD7EFE
        del self.installed[rva]
        with self.assertRaisesRegex(ValueError, "Unexpected shared owner JMP"):
            self.verify()
        self.installed[rva] = self.code.stop
        self.windows[rva] = self.jump(rva, self.code.stop)
        with self.assertRaisesRegex(ValueError, "Unexpected shared owner JMP"):
            self.verify()


if __name__ == "__main__":
    unittest.main()
