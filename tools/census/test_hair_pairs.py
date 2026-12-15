"""Verify the hair-pair census proof against the actual runner and item emitters."""
from pathlib import Path
import struct
import sys
import unittest

if __package__:
    from . import boundary_coverage as bc, hair_pairs as hair, terrain_indirection as terrain
else:
    import boundary_coverage as bc
    import hair_pairs as hair
    import terrain_indirection as terrain

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "title-startup"))
try:
    from installers.sched import attach_ps5_hair_compute_items as installer
finally:
    del sys.path[0]


class HairPairs(unittest.TestCase):
    def setUp(self):
        self.cuts = bc.load_entry_cuts(bc.ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")
        self.base, self.stage, self.thunks = {}, {}, {}
        iats = {"runner_enter": 0x0FF03B60, "runner_exit": 0x0FF03B68}
        for runner, start, anchor in zip(installer.RUNNERS[:2], (0x1003BDF0, 0x1003C205),
                                         ("c6058c65200600", "e96debffff")):
            name, original, _, rejoin, _ = runner
            self.place(installer.sym(name), original, start, installer.runner_thunk(start, runner, iats))
            at = installer.sym(rejoin) + bc.SHIFT
            self.base[at] = self.stage[at] = bytes.fromhex(anchor)
        for index, start, iat in [(0, 0x1003B437, 0x0FF03B00), (2, 0x1003B471, 0x0FF03B10)]:
            name, original, _, lea = installer.LIGHT[index]
            self.place(installer.sym(name), original, start, installer.light_thunk(start, lea, iat))

    def place(self, site, original, start, code):
        at = site + bc.SHIFT
        self.base[at] = bytes.fromhex(original)
        self.stage[at] = (b"\xe9" + struct.pack("<i", start - at - 5)).ljust(len(self.base[at]), b"\x90")
        self.thunks[start] = self.stage[start] = bytes(code)

    def review(self, base=terrain.BASE, stage=terrain.STAGE, outside=None):
        def section_at(at):
            return next((b".svtext" for start, code in self.thunks.items()
                         if start != outside and start <= at < start + len(code)), None)
        return hair.reviewed_sites(
            base, stage, lambda at, n: self.base.get(at, b"")[:n],
            lambda at, n: self.stage.get(at, b"")[:n], section_at, self.cuts,
        )

    def test_only_the_two_relocated_pairs_on_reviewed_images(self):
        self.assertEqual(self.review(), frozenset({0x06F6D5CF, 0x06F6D5E8, 0x06F6EBCA, 0x06F6EBE6}))
        self.assertFalse(self.review(base="different"))
        self.assertFalse(self.review(stage="different"))

    def test_each_callee_requires_whole_entry_ownership(self):
        for entry in (0x085425C0, 0x08542770):
            cut = self.cuts.pop(entry)
            self.assertFalse(self.review())
            self.cuts[entry] = bc.EntryCut("observer", cut.stock_prefix)
            self.assertFalse(self.review())
            self.cuts[entry] = cut

    def test_rejects_unmapped_or_truncated_thunks(self):
        for start, code in self.thunks.items():
            with self.subTest(start=hex(start)):
                self.assertFalse(self.review(outside=start))
                self.stage[start] = code[:24]
                self.assertFalse(self.review())
                self.stage[start] = code

    def test_every_reachable_byte_including_both_call_targets_and_rejoin_is_checked(self):
        for start, code in self.thunks.items():
            # runner_thunk appends an unreachable restore + UD2 after the E9.
            size = len(code) - 184 if len(code) > 29 else len(code)
            for i in range(size):
                with self.subTest(start=hex(start), offset=i):
                    self.stage[start] = code[:i] + bytes([code[i] ^ 1]) + code[i + 1:]
                    self.assertFalse(self.review())
            self.stage[start] = code

    def test_stock_windows_padded_detours_and_rejoin_anchors(self):
        for at in self.base:
            for image in (self.base, self.stage):
                original = image[at]
                for i in range(len(original)):
                    image[at] = original[:i] + bytes([original[i] ^ 1]) + original[i + 1:]
                    self.assertFalse(self.review(), (hex(at), i))
                image[at] = original


if __name__ == "__main__":
    unittest.main()
