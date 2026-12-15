"""Check both regular access guards against the installed thunk emitter."""
from pathlib import Path
import struct
import sys
import unittest

if __package__:
    from . import regular_access as access, terrain_indirection as terrain
else:
    import regular_access as access
    import terrain_indirection as terrain

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
try:
    from installers.abi import attach_ps5_regular_pixel_arm as installer
finally:
    del sys.path[0]


class RegularAccessTests(unittest.TestCase):
    def setUp(self):
        self.stock, self.stage, self.thunks = {}, {}, {}
        for (_, cut, resume, callee), start in zip(
                installer.BOOKKEEPING_GUARDS, (0x100949A5, 0x10094A81), strict=True):
            at = cut + terrain.SHIFT
            self.stock[at] = bytes.fromhex(installer.bookkeeping_raw(cut, callee))
            self.stage[at] = (b"\xe9" + struct.pack("<i", start - at - 5)).ljust(15, b"\x90")
            thunk = installer.build_bookkeeping_guard(start, cut, resume, callee)
            # finish() patches the displacements and appends an unreachable
            # reject tail after the unconditional jump to 0023F890.
            reachable = len(thunk.code)
            code = bytes(thunk.finish()[:reachable])
            self.thunks[start] = self.stage[start] = code

    def review(self, base=terrain.BASE, stage=terrain.STAGE, installed=True, unmapped=None):
        def section_at(addr):
            if addr != unmapped and any(start <= addr < start + len(code)
                                        for start, code in self.thunks.items()):
                return b".svtext"
            return None

        return access.reviewed_sites(
            base, stage, lambda at, n: self.stock.get(at, b"")[:n],
            lambda at, n: self.stage.get(at, b"")[:n], section_at, installed,
        )

    def test_only_both_reviewed_routes_with_native_access(self):
        self.assertEqual(self.review(), frozenset({0x0113CD86, 0x0113DA3A}))
        self.assertFalse(self.review(base="other"))
        self.assertFalse(self.review(stage="other"))
        self.assertFalse(self.review(installed=False))

    def test_requires_mapped_thunks_through_the_access_jump(self):
        for start, code in self.thunks.items():
            for addr in (start, start + len(code) - 1):
                with self.subTest(unmapped=hex(addr)):
                    self.assertFalse(self.review(unmapped=addr))

    def test_mutations_include_padding_both_return_paths_and_access_destination(self):
        for name, image in (("stock", self.stock), ("stage", self.stage)):
            for at, original in image.items():
                with self.subTest(image=name, at=hex(at), truncated=True):
                    image[at] = original[:-1]
                    self.assertFalse(self.review())
                for i, byte in enumerate(original):
                    with self.subTest(image=name, at=hex(at), offset=i):
                        image[at] = original[:i] + bytes([byte ^ 1]) + original[i + 1:]
                        self.assertFalse(self.review())
                image[at] = original


if __name__ == "__main__":
    unittest.main()
