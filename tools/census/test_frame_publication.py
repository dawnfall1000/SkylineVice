"""Isolated reader fixtures for the two inline frame publication blocks."""
import hashlib
import unittest
from unittest.mock import patch

if __package__:
    from . import frame_publication as frame
else:
    import frame_publication as frame


class FramePublicationTests(unittest.TestCase):
    constants = 0x0319CAC5
    roots = 0x0319D557
    rejoin = 0x0319D661

    def setUp(self):
        # Observed staged headers, independently of the verifier's RIP math.
        self.stage = {
            self.constants: bytes.fromhex(
                "65488b0425580000008b0d5445480c488b34c84881c640130000"
                "488d3d1a35e6fcff159c55d60c84c07504cd410f0be95e0a0000"
            ).ljust(self.roots - self.constants, b"\x90"),
            self.roots: bytes.fromhex(
                "65488b0425580000008b0dc23a480c488b34c84881c640130000"
                "488d3d882ae6fcff15124bd60c84c07504cd410f0be9d6000000"
            ).ljust(self.rejoin - self.roots, b"\x90"),
            self.rejoin: bytes.fromhex("48833d57c62507007550"),
        }
        self.stock = {
            self.constants: b"\xcc" * (self.roots - self.constants),
            self.roots: b"\xcd" * (self.rejoin - self.roots),
            self.rejoin: self.stage[self.rejoin],
        }
        # Pin the synthetic stock once, before tampering. No game files needed.
        self.digests = tuple(hashlib.sha256(self.stock[rva]).hexdigest()
                             for rva in (self.constants, self.roots))
        self.sections = {rva: b".elf0" for rva in self.stage}
        self.sections.update({0x0FF02088: b".svboot", 0x0FF02090: b".svboot"})

    def sites(self, base=frame.BASE, stage=frame.STAGE):
        return frame.reviewed_sites(
            base, stage,
            lambda at, n: self.stock.get(at, b"")[:n],
            lambda at, n: self.stage.get(at, b"")[:n],
            self.sections.get,
        )

    def test_exact_inventory_requires_both_pinned_images_and_stock_digests(self):
        self.assertFalse(self.sites())  # Production pins reject synthetic stock.
        with patch.object(frame, "STOCK_DIGESTS", self.digests):
            self.assertEqual(self.sites(), frozenset({
                0x0318CFD5, 0x0318D0D4, 0x0318D1D0, 0x0318D2D1, 0x0318D3CF,
                0x0318D4D6, 0x0318D54F, 0x0318D557, 0x0318D5ED,
            }))
            self.assertFalse(self.sites(base="changed"))
            self.assertFalse(self.sites(stage="changed"))

    def test_changed_tls_image_iat_refusal_jump_padding_or_rejoin(self):
        with patch.object(frame, "STOCK_DIGESTS", self.digests):
            for at, original in self.stage.items():
                for i in range(len(original)):
                    changed = bytearray(original)
                    changed[i] ^= 1
                    self.stage[at] = changed
                    self.assertFalse(self.sites(), f"accepted altered staged RVA {at + i:08X}")
                self.stage[at] = original

    def test_stock_tampering_truncation_and_wrong_sections(self):
        with patch.object(frame, "STOCK_DIGESTS", self.digests):
            for at, original in list(self.stock.items()):
                with patch.dict(self.stock, {at: original[:-1] + bytes([original[-1] ^ 1])}):
                    self.assertFalse(self.sites())
                for image in (self.stock, self.stage):
                    with patch.dict(image, {at: image[at][:-1]}):
                        self.assertFalse(self.sites())
            for at in list(self.sections):
                with patch.dict(self.sections, {at: b".svtext"}):
                    self.assertFalse(self.sites())


if __name__ == "__main__":
    unittest.main()
