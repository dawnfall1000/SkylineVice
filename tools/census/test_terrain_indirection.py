"""Isolated PE reader fixtures for the 0354D2FD terrain indirection cut."""
import struct
import unittest

if __package__:
    from .terrain_indirection import BASE, STAGE, installed, reviewed_sites
else:
    from terrain_indirection import BASE, STAGE, installed, reviewed_sites


class TerrainIndirectionTests(unittest.TestCase):
    entry = 0x0355D2FD
    rejoin = 0x0355E68B
    start = 0x100B2DEE
    body = bytes.fromhex(
        "488bb8d8ffffffbe36000000e8915216f1488d3dfad1f4ef"
        "ff15940ce5ff85c00f850c000000488b1d8d7134fae96bb84af30f0b"
    )

    def setUp(self):
        self.stock = {
            self.entry: bytes.fromhex("be36000000"),
            self.rejoin: bytes.fromhex("488b03483b45d0"),
        }
        self.stage = {self.rejoin: self.stock[self.rejoin]}
        self.place(self.start, self.body)

    def place(self, start, body):
        self.stage[self.entry] = b"\xe9" + struct.pack("<i", start - self.entry - 5)
        self.stage[start] = body

    def check(self, section=b".svtext"):
        return installed(
            lambda at, n: self.stock.get(at, b"")[:n],
            lambda at, n: self.stage.get(at, b"")[:n],
            lambda at: section if at in self.stage else None,
        )

    def test_only_reviewed_edges_on_the_pinned_pair(self):
        def verify(base, stage):
            return reviewed_sites(base, stage,
                lambda at, n: self.stock.get(at, b"")[:n],
                lambda at, n: self.stage.get(at, b"")[:n],
                lambda at: b".svtext")
        sites = verify(BASE, STAGE)
        self.assertEqual(len(sites), 18)
        self.assertIn(0x0354F200, sites)
        self.assertNotIn(0x0354C56E, sites)  # page refusal
        self.assertNotIn(0x0354F1A3, sites)  # feedback rollover
        self.assertFalse(verify("changed", STAGE))
        self.assertFalse(verify(BASE, "changed"))
        altered = bytearray(self.body)
        altered[26] ^= 8
        self.place(self.start, altered)
        self.assertFalse(verify(BASE, STAGE))

    def test_staged_bytes_and_relocated_thunk(self):
        self.assertEqual(self.check(), 0x0FF03AA0)
        start = 0x11000000
        code = bytearray(self.body)
        for end, target in [(17, 0x01218090), (24, 0), (30, 0x12000000),
                            (45, 0x0A3F9FA8), (50, self.rejoin)]:
            struct.pack_into("<i", code, end - 4, target - start - end)
        self.place(start, code)
        self.assertEqual(self.check(), 0x12000000)

    def test_only_iat_displacement_can_change_without_moving_thunk(self):
        for i in range(len(self.body)):
            if 26 <= i < 30:
                continue  # The census caller separately checks the import name.
            with self.subTest(offset=i):
                code = bytearray(self.body)
                code[i] ^= 1
                self.stage[self.start] = code
                self.assertIsNone(self.check())

    def test_rejects_wrong_section_truncation_or_wrong_entry(self):
        self.assertIsNone(self.check(b".text"))
        self.stage[self.start] = self.body[:-1]
        self.assertIsNone(self.check())
        self.stage[self.start] = self.body
        jump = self.stage[self.entry]
        for invalid in [jump[:-1], b"\xe8" + jump[1:], self.stock[self.entry]]:
            self.stage[self.entry] = invalid
            self.assertIsNone(self.check())
        self.stage[self.entry] = jump
        self.stock[self.entry] = bytes.fromhex("be37000000")
        self.assertIsNone(self.check())

    def test_rejoin_must_match_known_anchor_in_both_images(self):
        for images in [(self.stage,), (self.stock,), (self.stock, self.stage)]:
            for image in images:
                image[self.rejoin] = b"\xcc" * 7
            self.assertIsNone(self.check())
            for image in images:
                image[self.rejoin] = bytes.fromhex("488b03483b45d0")


if __name__ == "__main__":
    unittest.main()
