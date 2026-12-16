"""Exercise the queued copy census check with the actual installer and synthetic PE windows."""
from pathlib import Path
import sys
import unittest
from unittest.mock import patch

if __package__:
    from . import frame_compute_copies as copies
else:
    import frame_compute_copies as copies

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
try:
    from installers.sched import attach_ps5_frame_compute_copies as installer
finally:
    del sys.path[0]


class FrameComputeCopyTests(unittest.TestCase):
    def setUp(self):
        self.stock = {
            0x0319D68D: bytes.fromhex("0f8401020000"),
            0x0319D693: bytes.fromhex("e9b82c6a0c90909090"),
            0x0319D69C: bytes.fromhex("488d44102c"),
            0x0319D882: bytes.fromhex("e879d00dfd"),
            0x0319D894: bytes.fromhex("8b05f256d708b90100"),
        }
        thunk = bytearray()
        patches = []
        installer.install_frame_compute_copies(
            thunk, 0x100335FA, lambda symbol: 0x0FF03A00,
            lambda *args: patches.append(args), lambda at, n: self.stock[at][:n],
        )
        self.assertEqual(patches, [(0x0319D69C, "488d44102c", 0x100335FA, b"\xe9")])
        self.stage = self.stock.copy()
        self.stage[0x0319D69C] = bytes.fromhex("e9595fe90c")
        self.stage[0x100335FA] = bytes(thunk)
        self.sections = {at: b".elf0" for at in self.stock}
        self.sections.update({0x100335FA: b".svtext", 0x100335FA + 594: b".svtext",
                              0x0FF03A00: b".svboot"})

    def sites(self, base=copies.BASE, stage=copies.STAGE):
        return copies.reviewed_sites(
            base, stage, lambda at, n: self.stock.get(at, b"")[:n],
            lambda at, n: self.stage.get(at, b"")[:n], self.sections.get,
        )

    def test_only_the_bypassed_call_on_the_reviewed_pair(self):
        self.assertEqual(self.sites(), frozenset({0x0318D882}))
        self.assertFalse(self.sites(base="other"))
        self.assertFalse(self.sites(stage="other"))

    def test_every_window_and_thunk_byte_including_refusal_and_rejoin(self):
        for image in (self.stock, self.stage):
            for at, original in list(image.items()):
                with patch.dict(image, {at: original[:-1]}):
                    self.assertFalse(self.sites(), f"accepted truncated window {at:08X}")
                for i, byte in enumerate(original):
                    changed = original[:i] + bytes([byte ^ 1]) + original[i+1:]
                    with patch.dict(image, {at: changed}):
                        self.assertFalse(self.sites(), f"accepted mutation at {at + i:08X}")

    def test_rejects_misplaced_gate_tls_detour_thunk_iat_and_rejoin(self):
        for at in list(self.sections):
            with patch.dict(self.sections, {at: b".other"}):
                self.assertFalse(self.sites(), f"accepted wrong section at {at:08X}")


if __name__ == "__main__":
    unittest.main()
