"""Check that CPU-only settings dispatch and state interning stay stock."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.sched import attach_ps5_row180_p1_settings as settings
from installers.sched import attach_ps5_row189_vehicle_depth_state as vehicle


class StockCpuGuards(unittest.TestCase):
    def assert_audit_only(self, windows, invoke):
        scene = bytearray(b"existing scene bytes")
        before = bytes(scene)
        seen = []

        def read(at, count):
            seen.append(at)
            self.assertEqual(count, len(windows[at]))
            return windows[at]

        def retarget(*_):
            self.fail("stock live operands must not be checked by a detour")

        invoke(scene, retarget, read)
        self.assertCountEqual(seen, windows.keys())
        self.assertEqual(scene, before)

        # Keep rejecting a mismatched executable, not a live title state.
        for changed in windows:
            with self.subTest(address=hex(changed)), self.assertRaises(ValueError):
                invoke(scene, retarget, lambda at, n: b"" if at == changed else read(at, n))
            self.assertEqual(scene, before)

    def test_row180_settings_keeps_both_paths_and_original_failure(self):
        windows = {va + settings.PE_BIAS: bytes.fromhex(raw)
                   for va, raw in (settings.ANCHORS | settings.CUTS).items()}
        self.assert_audit_only(windows, lambda scene, patch, read:
                               settings.install_row180_p1_settings(
                                   scene, 0x10000000, patch, read, enable=True))

    def test_row189_stock_interner_accepts_all_live_keys(self):
        windows = {va + vehicle._PE_SHIFT: raw for va, raw in vehicle._CHECKS}
        self.assert_audit_only(windows, lambda scene, patch, read:
                               vehicle.install_row189_vehicle_depth_state(
                                   scene, 0x10000000, patch, read))


if __name__ == "__main__":
    unittest.main()
