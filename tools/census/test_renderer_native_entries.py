"""Verify whole-entry manifest claims against the actual retail thunk emitters."""
from pathlib import Path
import struct
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "title-startup")]
try:
    import boundary_coverage as bc
    from installers.frame import attach_ps5_camera_cache_cuts as camera
    from installers.post import attach_ps5_regular_decoration as decoration
    from installers.sched import attach_ps5_c25_frame as c25
    from installers.sched import attach_ps5_render_phase_cuts as phase
    from installers.sched import attach_ps5_renderer_context_cuts as context
    from installers.sched.attach_ps5_row188_189 import _RESTORE, _SAVE
finally:
    del sys.path[:2]


BASE = 0x20000000
PREFIX = bytes.fromhex("554889e54157")
TAILS = {
    # Entry -> native export, instructions through the image-base LEA opcode.
    0x02BB3BA0: (b"skylinevice_decoration_scene_lists", "4889fe488d3d"),
    0x011F6070: (b"skylinevice_begin_render_phase_job", "488d0d"),
    0x011F61E0: (b"skylinevice_end_render_phase_job", "488d3d"),
    0x0196D630: (b"skylinevice_update_camera_constant_binding", "488d35"),
    0x011E0630: (b"skylinevice_reset_camera_and_default_constant_binding", "488d3d"),
}
PARTIAL = (0x03837D00, 0x011F7180, 0x00920B80, 0x0092E0D0, 0x009308D0)


def rel32(end, target):
    return struct.pack("<i", target - end)


class RendererNativeEntries(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.cuts = bc.load_entry_cuts(bc.ROOT / "docs/engine/boundary-coverage/entry-cuts.tsv")
        cls.imports = {}
        cls.entries = {}

        def iat(symbol):
            return cls.imports.setdefault(symbol, 0x30000000 + 8 * len(cls.imports))

        def emit(install, windows=None):
            code = bytearray()
            patches = []

            def patch(site, original, target, opcode):
                patches.append((site - bc.SHIFT, bytes.fromhex(original), target, opcode))

            args = [code, BASE, iat, patch]
            if windows is not None:
                stock = {site + bc.SHIFT: bytes.fromhex(data) for site, data in windows}
                args.append(lambda rva, size: stock[rva][:size])
            install(*args)
            # Bound each fragment at the next emitted cut, including interior
            # cuts that intentionally rejoin stock in these same installers.
            ends = [p[2] for p in patches[1:]] + [BASE + len(code)]
            for (entry, original, start, opcode), end in zip(patches, ends):
                cls.entries[entry] = original, start, opcode, bytes(code[start - BASE:end - BASE])

        emit(decoration.install_decoration_scene_lists)
        emit(phase.install_render_phase_cuts)
        emit(context.install_renderer_context_cuts)
        emit(c25.install_c25_frame, [(c25.SITE, c25.ORIGINAL), *c25._ANCHORS])
        emit(camera.install_camera_cache_cuts, [(site, data) for site, data, _, _ in camera.CUTS])

    def test_whole_manifest_matches_installed_prologues(self):
        for entry in (*TAILS, 0x000B55E0, 0x040A7040):
            with self.subTest(entry=hex(entry)):
                original, start, opcode, _ = self.entries[entry]
                self.assertEqual(opcode, b"\xe9")
                self.assertEqual(original[:6], PREFIX)
                cut = self.cuts[entry]
                self.assertEqual(cut.scope, "whole")
                self.assertTrue(cut.stock_prefix.startswith(PREFIX))
                self.assertTrue(original.startswith(cut.stock_prefix))
                staged = opcode + rel32(entry + bc.SHIFT + 5, start) + b"\x90" * (len(original) - 5)
                self.assertTrue(bc.whole_entry_installed(
                    entry, self.cuts, lambda _, n: original[:n], lambda _, n: staged[:n]))

    def test_camera_guard_requires_both_native_callees(self):
        stock, stage = {}, {}
        dependencies = (0x0196D630, 0x040A7040)
        for entry in dependencies:
            original, start, opcode, _ = self.entries[entry]
            at = entry + bc.SHIFT
            stock[at] = original
            stage[at] = (opcode + rel32(at + 5, start)).ljust(len(original), b"\x90")

        def credit(cuts, staged, status="callee-stock-guard"):
            coverage = {0x00136AE0: status}
            bc.enforce_native_prerequisites(coverage, cuts, lambda at, n: stock[at][:n],
                                            lambda at, n: staged[at][:n])
            return coverage[0x00136AE0]

        self.assertEqual(credit(self.cuts, stage), "callee-stock-guard")
        self.assertIsNone(credit(self.cuts, stage, None))
        for entry in dependencies:
            with self.subTest(entry=hex(entry)):
                at = entry + bc.SHIFT
                self.assertIsNone(credit(self.cuts, {**stage, at: stock[at]}))
                cuts = self.cuts.copy()
                cut = cuts.pop(entry)
                self.assertIsNone(credit(cuts, stage))
                cuts[entry] = bc.EntryCut("partial", cut.stock_prefix)
                self.assertIsNone(credit(cuts, stage))

    def test_missing_access_bridge_withdraws_all_three_declaration_rules(self):
        producers = (0x013444E0, 0x00219B00, 0x0131FD30)
        coverage = dict.fromkeys(producers, "callee-stock-guard")
        bc.enforce_native_prerequisites(coverage, {}, lambda *_: b"", lambda *_: b"")
        self.assertEqual(coverage, dict.fromkeys(producers))

    def test_tail_calls_only_the_named_native_owner(self):
        for entry, (symbol, setup) in TAILS.items():
            with self.subTest(entry=hex(entry)):
                _, start, _, code = self.entries[entry]
                expected = bytes.fromhex(setup)
                expected += rel32(start + len(expected) + 4, 0)
                expected += b"\xff\x25" + rel32(start + len(expected) + 6, self.imports[symbol])
                self.assertEqual(code, expected)

    def test_saved_calls_return_or_trap_without_stock_rejoin(self):
        for entry, symbol, setup in (
            (0x000B55E0, b"skylinevice_c25_frame", "4c8b9c2400020000498bb3d0000000488d3d"),
            (0x040A7040, b"skylinevice_camera_cache_touch", "31ff488d35"),
        ):
            with self.subTest(entry=hex(entry)):
                _, start, _, code = self.entries[entry]
                expected = bytes(_SAVE) + bytes.fromhex(setup)
                expected += rel32(start + len(expected) + 4, 0)
                if entry == 0x040A7040:
                    expected += b"\xba" + struct.pack("<I", entry)
                expected += bytes.fromhex("c5f877ff15")
                expected += rel32(start + len(expected) + 4, self.imports[symbol])
                if entry == 0x000B55E0:
                    # cmp eax,1 / jne reject skips exactly the success restore and RET.
                    expected += bytes.fromhex("83f8010f85") + struct.pack("<i", len(_RESTORE) + 1)
                expected += bytes(_RESTORE) + b"\xc3"
                expected += bytes(_RESTORE) + b"\x0f\x0b"
                self.assertEqual(code, expected)

    def test_partial_entries_do_not_gain_coverage_from_a_jump(self):
        for entry in PARTIAL:
            with self.subTest(entry=hex(entry)):
                cut = self.cuts[entry]
                self.assertEqual(cut.scope, "partial")
                staged = b"\xe9" + rel32(entry + bc.SHIFT + 5, BASE)
                staged += b"\x90" * (len(cut.stock_prefix) - 5)
                self.assertFalse(bc.whole_entry_installed(
                    entry, self.cuts, lambda _, n: cut.stock_prefix[:n], lambda _, n: staged[:n]))


if __name__ == "__main__":
    unittest.main()
