"""Synthetic PE readers for the pinned 0113CF44 regular UI prepass cut."""
import struct
import unittest

if __package__:
    from .regular_prepass import BASE, STAGE, reviewed_sites
else:
    from regular_prepass import BASE, STAGE, reviewed_sites


class RegularPrepassTests(unittest.TestCase):
    entry = 0x0114CF44
    rejoin = 0x0114D10C
    thunk = 0x0FF0ECC2

    def setUp(self):
        self.stock = {
            self.entry: bytes.fromhex("48833d74cd2a0900"),
            self.rejoin: bytes.fromhex("488dbd70ffffff"),
        }
        # Construct relative operands independently from their reviewed targets.
        def rel(target, end):
            return struct.pack("<i", target - self.thunk - end)

        self.stage = {
            self.entry: b"\xe9" + struct.pack("<i", self.thunk - self.entry - 5) + b"\x90" * 3,
            self.thunk: (
                bytes.fromhex("488db570ffffff488b9560ffffff4c89f14d89f8")
                + b"\x48\x8d\x3d" + rel(0, 27)
                + b"\xff\x15" + rel(0x0FF02180, 33)
                + bytes.fromhex("84c075020f0be9") + rel(self.rejoin, 44)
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

    def test_only_mode_15_rectangle_calls(self):
        sites = self.check()
        self.assertIsInstance(sites, frozenset)
        self.assertEqual(sites, {0x0113CFD5, 0x0113D097, 0x0113D107})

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
        self.stock[self.rejoin] = self.stage[self.rejoin] = b"\x90" * 7
        self.assertFalse(self.check())


if __name__ == "__main__":
    unittest.main()
