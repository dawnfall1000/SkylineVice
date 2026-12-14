import tempfile
import unittest
from pathlib import Path

if __package__:
    from .shallow_coverage import read_shallow
else:
    from shallow_coverage import read_shallow


class ShallowCoverage(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.log = Path(tmp.name) / "boot.err"
        self.stages = {"5-1396": {"code_hash": "0123456789abcdef"},
                       "5-1427": {"code_hash": "fedcba9876543210"}}
        self.passes = {
            ("shallowWaterSim", 7): dict(technique_id="0", kind="compute", variation="0", stages="5-1396"),
            ("shallowWaterSim", 8): dict(technique_id="0", kind="compute", variation="35", stages="5-1427"),
            ("shallowWaterSim", 9): dict(technique_id="0", kind="vertex", variation="10", stages="0-12"),
            ("shallowWaterSim", 10): dict(technique_id="1", kind="compute", variation="0", stages="5-1396"),
        }
        prefix = "[host] SkylineVice shallow-coverage v1 variation="
        self.a = prefix + "0 stage=5-1396 hash=0123456789abcdef state=built\n"
        self.b = prefix + "35 stage=5-1427 hash=fedcba9876543210 state=indexed\n"
        self.summary = "SkylineVice ShallowWaterSim prewarm: 1/2 Vulkan compute pipelines built\n"

    def read(self, text):
        self.log.write_text(text, encoding="utf-8")
        return read_shallow([self.log], self.stages, self.passes)

    def test_receipts_keep_locations_and_aggregate_is_not_evidence(self):
        self.assertEqual(self.read(self.summary), {})
        self.assertEqual(self.read(self.b + self.a + self.summary + self.a + self.b), {
            ("shallowWaterSim", 7): [("built", "boot.err", 2), ("built", "boot.err", 4)],
            ("shallowWaterSim", 8): [("indexed", "boot.err", 1), ("indexed", "boot.err", 5)],
        })

    def test_interleaved_diagnostic_preserves_source_and_strict_totals(self):
        joined = self.a.rstrip() + "SkylineVice bink_ui_frame_bind movie=1\n"
        self.assertEqual(self.read(joined + self.b + self.summary)[("shallowWaterSim", 7)],
                         [("built", "boot.err", 1)])
        for bad in (self.a.rstrip() + self.b, self.a.rstrip() + "x\n" + self.b):
            with self.assertRaises(ValueError):
                self.read(bad + self.summary)

    def test_bink_header_requires_all_fields_and_a_complete_receipt(self):
        header = " movie=0x101426bda0 hbink=0x1014bb9d00 decode_generation=6 decoded_frame=6"
        for kind in ("draw", "upload"):
            suffix = "bink_frame_" + kind + header + " set=0\n"
            joined = self.a.rstrip() + suffix + self.b + self.summary
            self.assertEqual(self.read(joined)["shallowWaterSim", 7], [("built", "boot.err", 1)])
            for bad in (joined.replace(kind, "reset"), joined.replace("movie=0x", "movie="),
                        joined.replace(" hbink=", " handle="), joined.replace("generation=6", "generation="),
                        joined.replace("decoded_frame=6", "decoded_frame=6x"),
                        joined.replace("builtbink", "built!bink")):
                with self.subTest(bad=bad), self.assertRaises(ValueError):
                    self.read(bad)

    def test_split_prewarm_consumes_exactly_one_totals_line(self):
        draw = "SkylineVice sf-hal draw #40: scaleform_shaders_base2 technique 32.0\n"
        split = self.summary.replace("1/2", draw + "1/2")
        self.log.write_text(self.a + self.b + split + self.b + self.a + self.summary, encoding="utf-8")
        evidence = read_shallow([self.log], self.stages, self.passes, require_current=True)
        self.assertEqual(evidence["shallowWaterSim", 8], [("indexed", "boot.err", 2),
                                                        ("indexed", "boot.err", 5)])
        for bad in (split.replace("#40", "#x"), split.replace("sf-hal draw", "unrelated"),
                    split.replace("1/2", "2/2"), split.replace("1/2", "1/3"),
                    split.replace("1/2", "\n1/2"), split.replace("1/2", self.a + "1/2"),
                    split.replace("1/2", self.summary + "1/2"), split.rstrip() + " extra\n",
                    split.partition("\n")[0]):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                self.read(self.a + self.b + bad)

    def test_missing_identity_only_for_failure(self):
        row = self.b.replace("5-1427", "-").replace("fedcba9876543210", "-")
        with self.assertRaises(ValueError):
            self.read(self.a + row)
        evidence = self.read(self.a + row.replace("indexed", "failed"))
        self.assertEqual(evidence["shallowWaterSim", 8], [("failed", "boot.err", 2)])

    def test_fail_closed(self):
        for text in (self.a, self.a + self.summary + self.b, self.a + self.a + self.b,
                     self.a + self.b + self.summary.replace("1/2", "2/2"),
                     self.a + self.b.replace("35", "10"), self.a + self.b.replace("v1", "v2"),
                     self.a + self.b.replace("1427", "1396"),
                     self.a + self.b.replace("fedc", "0000"),
                     self.a + self.b.replace("indexed", "unknown")):
            with self.subTest(text=text), self.assertRaises(ValueError):
                self.read(text)

    def test_strict_current_boot(self):
        for text in ("", self.summary, self.a + self.b, self.a + self.b + self.summary * 2):
            self.log.write_text(text, encoding="utf-8")
            with self.assertRaises(ValueError):
                read_shallow([self.log], self.stages, self.passes, require_current=True)
        self.log.write_text(self.a + self.b + self.summary, encoding="utf-8")
        self.assertEqual(len(read_shallow([self.log], self.stages, self.passes, True)), 2)

    def test_partial_logs_do_not_complete_each_other(self):
        other = self.log.with_name("next.err")
        self.log.write_text(self.a, encoding="utf-8")
        other.write_text(self.b, encoding="utf-8")
        with self.assertRaises(ValueError):
            read_shallow([self.log, other], self.stages, self.passes)


if __name__ == "__main__":
    unittest.main()
