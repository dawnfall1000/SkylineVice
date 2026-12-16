"""Synthetic PE readers for the pinned 0354A3AF feedback cut."""
import struct
import unittest

if __package__:
    from .terrain_feedback import BASE, STAGE, reviewed_sites
else:
    from terrain_feedback import BASE, STAGE, reviewed_sites


class TerrainFeedbackTests(unittest.TestCase):
    entry = 0x0355A3AF
    rejoin = 0x0355B0D7
    thunk = 0x100B2D9D

    def setUp(self):
        self.stock = {
            self.entry: bytes.fromhex("48833d09f9e90600"),
            self.rejoin: bytes.fromhex("8b058711e20885c00f"),
        }
        # Construct relative operands independently from their reviewed targets.
        def rel(target, end):
            return struct.pack("<i", target - self.thunk - end)

        self.stage = {
            self.entry: b"\xe9" + struct.pack("<i", self.thunk - self.entry - 5) + b"\x90" * 3,
            self.thunk: (
                b"\x48\x8d\x3d" + rel(0, 7)
                + b"\xff\x15" + rel(0x0FF03A90, 13)
                + bytes.fromhex("85c00f8505000000e9") + rel(self.rejoin, 26) + b"\x0f\x0b"
            ),
            self.rejoin: self.stock[self.rejoin],
        }

    def check(self, base=BASE, stage=STAGE, section=b".svtext"):
        return reviewed_sites(
            base, stage,
            lambda at, n: self.stock.get(at, b"")[:n],
            lambda at, n: self.stage.get(at, b"")[:n],
            lambda at: section if at == self.thunk else None,
        )

    def test_only_feedback_sites_including_cold_rollovers(self):
        sites = self.check()
        self.assertEqual(sites, {
            0x0354A781, 0x0354AB6F, 0x0354AE19, 0x0354B0D2,
            0x0354F17F, 0x0354F191, 0x0354F1A3,
        })
        self.assertNotIn(0x0354C56E, sites)  # page refusal
        self.assertNotIn(0x0354F1D1, sites)  # indirection rollover

    def test_wrong_image_or_section(self):
        self.assertFalse(self.check(base=STAGE))
        self.assertFalse(self.check(stage=BASE))
        self.assertFalse(self.check(section=b".text"))
        self.assertFalse(self.check(section=None))

    def test_every_window_is_required_in_full(self):
        for name, image in [("base", self.stock), ("stage", self.stage)]:
            for at, original in image.items():
                with self.subTest(image=name, at=hex(at), truncated=True):
                    image[at] = original[:-1]
                    self.assertFalse(self.check())
                for i in range(len(original)):
                    with self.subTest(image=name, at=hex(at), offset=i):
                        altered = bytearray(original)
                        altered[i] ^= 1
                        image[at] = altered
                        self.assertFalse(self.check())
                image[at] = original

    def test_matching_unreviewed_rejoin_is_rejected(self):
        self.stock[self.rejoin] = self.stage[self.rejoin] = b"\x90" * 9
        self.assertFalse(self.check())


if __name__ == "__main__":
    unittest.main()
