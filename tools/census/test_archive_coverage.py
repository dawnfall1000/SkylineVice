"""Synthetic negative cases for the archive audit. No dump required."""
import struct
import tempfile
import unittest
from pathlib import Path

if __package__:
    from . import archive_coverage as audit, archive_raw as raw
else:
    import archive_coverage as audit
    import archive_raw as raw


class Coverage(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.catalog = dict(effects=1, stages={
            "0-2": ("v", 1, 200, 200), "1-3": ("p", 2, 400, 200),
            "5-6": ("unused", 3, 600, 200)},
            passes={(0, 0): ("surface", 0, "draw", 0, "0-2,1-3", 1100)})
        self.stage = self.root / "stages.tsv"
        self.stage.write_text(
            "stage\tname\tkey\twrapper_start\twrapper_len\tstate\tcode_hash\n"
            "0-2\tv\t1\t200\t200\tready\t1234567890abcdef\n"
            "1-3\tp\t2\t400\t200\tready\t1234567890abcdef\n"
            "5-6\tunused\t3\t600\t200\tretail_skip\t-\n")
        (self.root / "effects.count").write_text("1")
        self.passes = self.root / "passes.tsv"
        self.passes.write_text(
            "effect_id\teffect\ttechnique_id\ttechnique\tvariation\tpass\tstages\trecord\tkind\tprimary\tfragment\n"
            "0\tsurface\t0\tdraw\t0\t0\t0-2,1-3\t1100\tfast_launch\trefused X\tpixel lowered\n")
        self.model = self.root / "model.tsv"
        self.model.write_text("effect\tpass\tstage\tfragment\tcode_hash\tresult\n"
                              "surface\t0\t0-2\tSome(3)\t1234567890abcdef\tno selector\n")
        (self.root / "proxy.tsv").write_text(self.model.read_text().replace("stage","vertex").replace("0-2","2"))

    def verify(self):
        return audit.verify_member(self.root, self.catalog)

    def test_refusals_and_unused_programs_survive(self):
        stages, passes, summary = self.verify()
        self.assertEqual(summary["unreferenced"], 1)
        self.assertEqual(summary["generic_primary_lowered"], 0)
        self.assertEqual(audit.routes(self.root, stages, passes)[("surface", 0)]["model"], "no selector")

    def test_dropped_unused_stage(self):
        self.stage.write_text(self.stage.read_text().split("5-6")[0])
        with self.assertRaisesRegex(ValueError, "missing stages"):
            self.verify()

    def test_equal_counts_wrong_identity(self):
        self.passes.write_text(self.passes.read_text().replace("0-2,1-3", "0-2"))
        with self.assertRaisesRegex(ValueError, "wrong or duplicate"):
            self.verify()

    def test_duplicate_pass(self):
        self.passes.write_text(self.passes.read_text()+self.passes.read_text().splitlines()[-1]+"\n")
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.verify()

    def test_no_model_candidate(self):
        self.model.write_text(self.model.read_text().splitlines()[0]+"\n")
        with self.assertRaisesRegex(ValueError, "untested"):
            audit.routes(self.root, *self.verify()[:2])

    def test_wrong_fragment(self):
        self.model.write_text(self.model.read_text().replace("Some(3)", "Some(4)"))
        with self.assertRaisesRegex(ValueError, "wrong model"):
            audit.routes(self.root, *self.verify()[:2])

    def test_stale_recording(self):
        stages, passes, _ = self.verify()
        log = self.root / "boot.err"
        log.write_text("observed model mesh indirect recorded: effect=surface pass=0 stage=StageId { family: 0, ordinal: 4 }\n")
        with self.assertRaisesRegex(ValueError, "stale stage"):
            audit.observations([log], passes, stages)

    def test_proxy_variants_and_refusal(self):
        stages, passes, _ = self.verify()
        log = self.root / "boot.err"
        log.write_text("".join(
            f'native-proxy-{route}-draw: {route} mesh list recorded graph=Some(x) effect=Some("surface") '
            'pass=Some(0) stage=Some((0, 2, 1234567890abcdef))\n'
            for route in ("cleared", "private", "primary"))
            + "native model phase 0 refused: reason: surface pass 0: unsupported\n")
        events = audit.observations([log], passes, stages)
        self.assertEqual([x[0] for x in events["surface",0]], ["proxy_recorded"]*3+["model_refused"])

    def test_adapter_cannot_reclassify_fast_launch(self):
        stages, passes, _ = self.verify()
        base = raw.MEMBERS["main"][0]
        data = bytearray(base + 512)
        header = base + 216
        stages["0-2"]["code_start"] = "372"
        struct.pack_into("<Q", data, header+40, 24)
        struct.pack_into("<II", data, header+72, 0x2d5, 0x82030)
        self.assertEqual(audit.check_launch_modes("main", data, stages, passes)["fast_launch"], 1)
        passes["surface", 0]["kind"] = "other_ngg"
        with self.assertRaisesRegex(ValueError, "disagrees"):
            audit.check_launch_modes("main", data, stages, passes)
        struct.pack_into("<I", data, header+76, 0xDEAD)
        with self.assertRaisesRegex(ValueError, "review new VGT"):
            audit.check_launch_modes("main", data, stages, passes)

    def test_stale_isa_with_matching_range(self):
        data = bytearray(raw.MEMBERS["main"][0] + 20)
        struct.pack_into("<II4s", data, len(data)-12, 0, 4, b"abcd")
        row = dict(state="ready", wrapper_start=0, code_start=16, code_len=4,
                   code_hash="fc179f83ee0724dd")
        audit.code_index(self.root, "main", data, {"0-1": row})
        data[-1] ^= 1
        with self.assertRaisesRegex(ValueError, "stale ISA"):
            audit.code_index(self.root, "main", data, {"0-1": row})

    def test_missing_primary_probe(self):
        self.passes.write_text(self.passes.read_text().replace("refused X", "-"))
        with self.assertRaisesRegex(ValueError, "unclassified"):
            self.verify()

    def test_unlisted_wrapper(self):
        with self.assertRaisesRegex(ValueError, "unaccounted"):
            raw._check_markers(raw.PROGRAM*2, raw.PROGRAM, [0])

    def test_truncated_member_cannot_read_neighbor(self):
        with self.assertRaisesRegex(ValueError, "exceeds member"):
            raw._member(b"SGD5"+bytes(64), 0, 12)


if __name__ == "__main__":
    unittest.main()
