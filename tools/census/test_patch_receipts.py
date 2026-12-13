"""Synthetic water patch recording chains in the world71s diagnostic format."""
import csv
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .patch_receipts import audit_patches
else:
    from patch_receipts import audit_patches


PREFIX = "SkylineVice frame graph mainview: water patch "
FRAME = "FrameGeneration { owner: 1, epoch: 1286, slot: 2, generation: 427 }"
COMMAND = "0xff24f638d0"
CAP = "cap=[152000, 650]"
RESET = (f"{PREFIX}CS2902 recorded {FRAME} command={COMMAND} groups=1x1x1 "
         "patches=516 flags=[1, 1] direct=[a, b, c, d, e] effect=0xff/0 "
         "pass=Some((850, 0)) reset=[a, b]")
DIRECT = (f"{PREFIX}recorded {FRAME} {COMMAND} 062CE751 CS2906 [516,1,1] variation=3 {CAP} "
          'bank=Ok("rows=516 populated=516 bytes=361200 work=2064 samples=0") inputs=[]')
INDIRECT = f"{PREFIX}CS2907 recorded {FRAME} {COMMAND} args=+20h {CAP}"
CULL_RESET = RESET.replace("water patch", "water cull")
CULL = (f"SkylineVice frame graph mainview: water cull CS2909 recorded {FRAME} "
        f"{COMMAND} cap=152000 output=160000")
GENERATION = "\n".join([RESET, DIRECT, INDIRECT])


class PatchReceipts(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def rows(self, *texts):
        logs = []
        for i, text in enumerate(texts):
            path = self.root / f"boot{i}.err"
            path.write_bytes(text.encode())
            logs.append(path)
        self.summary = audit_patches(self.root, logs)
        with (self.root / "patch_receipts.tsv").open(encoding="utf-8", newline="") as src:
            return list(csv.DictReader(src, delimiter="\t"))

    def test_order_and_joined_lines(self):
        rows = self.rows("prefix " + RESET + "\r\nnoise\n" + DIRECT + INDIRECT)
        self.assertEqual([(r["log"], r["line"], r["kind"], r["status"]) for r in rows], [
            ("boot0.err", "1", "reset", "recorded"),
            ("boot0.err", "3", "direct", "paired"),
            ("boot0.err", "3", "indirect", "chain"),
        ])

    def test_every_frame_field_and_command_must_match(self):
        for old, new in [("owner: 1", "owner: 3"), ("epoch: 1286", "epoch: 1287"),
                         ("slot: 2", "slot: 0"), ("generation: 427", "generation: 428"),
                         (COMMAND, "0xff24f63900")]:
            with self.subTest(field=old):
                rows = self.rows(RESET + "\n" + DIRECT.replace(old, new),
                                 RESET + "\n" + DIRECT + "\n" + INDIRECT.replace(old, new))
                self.assertEqual([r["status"] for r in rows],
                                 ["recorded", "unmatched", "recorded", "paired", "unmatched"])

    def test_patch_count_and_both_caps_must_match(self):
        for old, new in [("152000", "152001"), ("650", "651")]:
            with self.subTest(cap=old):
                rows = self.rows(RESET + "\n" + DIRECT.replace("516", "517"),
                                 RESET + "\n" + DIRECT + "\n" + INDIRECT.replace(old, new))
                self.assertEqual([r["status"] for r in rows],
                                 ["recorded", "unmatched", "recorded", "paired", "unmatched"])

    def test_no_future_or_cross_log_match(self):
        rows = self.rows(INDIRECT + DIRECT + RESET + DIRECT, INDIRECT + "\n" + DIRECT)
        self.assertEqual([r["status"] for r in rows],
                         ["unmatched", "unmatched", "recorded", "paired", "unmatched", "unmatched"])

    def test_duplicate_reset_cannot_select_a_unique_predecessor(self):
        rows = self.rows("\n".join([RESET, RESET, DIRECT, INDIRECT]))
        self.assertEqual([r["status"] for r in rows[:3]], ["recorded", "recorded", "ambiguous"])
        self.assertIn(rows[3]["status"], {"ambiguous", "unmatched"})

    def test_truncated_markers_cannot_borrow_later_fields(self):
        rows = self.rows(RESET.split("patches=")[0] + DIRECT.split("cap=")[0]
                         + INDIRECT.split("650")[0])
        self.assertEqual([(r["kind"], r["status"]) for r in rows],
                         [("reset", "malformed"), ("direct", "malformed"),
                          ("indirect", "malformed")])

    def test_cull_follows_separate_reset_on_same_primary(self):
        rows = self.rows(GENERATION + CULL_RESET + CULL)
        self.assertEqual([r["kind"] for r in rows],
                         ["reset", "direct", "indirect", "cull_reset", "cull"])
        self.assertEqual([r["status"] for r in rows],
                         ["recorded", "paired", "chain", "cull_reset_paired", "cull_chain"])
        self.assertEqual(rows[-1]["previous_offset"], rows[-2]["marker_char_offset"])
        self.assertEqual(rows[-1]["output_capacity"], "160000")
        self.assertEqual(rows[-1]["patches"], "516")
        self.assertEqual(self.summary["statuses"], {"recorded": 1, "paired": 1, "chain": 1,
                                                    "cull_reset_paired": 1, "cull_chain": 1})

    def test_missing_cull_successors_and_log_isolation(self):
        rows = self.rows(GENERATION, CULL_RESET + CULL, GENERATION + CULL_RESET)
        self.assertEqual([r["status"] for r in rows[3:5]], ["unmatched", "unmatched"])
        self.assertEqual(self.summary["statuses"]["indirect_without_successor"], 1)
        self.assertEqual(self.summary["last_statuses"]["cull_reset_without_successor"], 1)
        self.assertEqual(rows[-1]["next_observed"], "no")

    def test_cull_requires_generation_in_order_and_matching_count(self):
        for prefix in [RESET, RESET + DIRECT, INDIRECT + RESET + DIRECT,
                       GENERATION.replace("650]", "649]", 1)]:
            with self.subTest(prefix=prefix):
                rows = self.rows(prefix + CULL_RESET + CULL)
                self.assertEqual([r["status"] for r in rows[-2:]], ["unmatched", "unmatched"])
        rows = self.rows(GENERATION + CULL_RESET.replace("516", "517") + CULL)
        self.assertEqual([r["status"] for r in rows[-2:]], ["unmatched", "unmatched"])

    def test_cull_capacity_and_identity(self):
        for old, new in [("152000", "152001"), (COMMAND, "0x12"), ("slot: 2", "slot: 1")]:
            with self.subTest(field=old):
                rows = self.rows(GENERATION + CULL_RESET + CULL.replace(old, new))
                self.assertEqual(rows[-1]["status"], "unmatched")
                self.assertEqual(rows[-2]["next_observed"], "no")
        rows = self.rows(GENERATION + CULL_RESET + CULL.replace("160000", "100"))
        self.assertEqual(rows[-1]["status"], "malformed")

    def test_cull_zero_work_requires_only_two_ordered_resets(self):
        first = RESET.replace("516", "0")
        second = CULL_RESET.replace("516", "0")
        rows = self.rows(first + second + CULL, second + first + CULL, first + CULL)
        self.assertEqual([r["status"] for r in rows[:3]],
                         ["recorded", "cull_reset_paired", "cull_chain"])
        self.assertEqual(rows[2]["jobs"], "-")
        self.assertEqual(rows[5]["status"], "unmatched")
        self.assertEqual(rows[-1]["status"], "unmatched")
        for middle in [DIRECT, INDIRECT]:
            with self.subTest(middle=middle):
                rows = self.rows(first + middle + second + CULL)
                self.assertEqual(rows[-1]["status"], "unmatched")

    def test_cull_ambiguous_and_truncated(self):
        for prefix in [GENERATION + INDIRECT, GENERATION + CULL_RESET]:
            with self.subTest(prefix=prefix):
                rows = self.rows(prefix + CULL_RESET + CULL)
                self.assertEqual([r["status"] for r in rows[-2:]], ["ambiguous", "ambiguous"])
        rows = self.rows(CULL_RESET.split("patches=")[0] + CULL.split("output=")[0])
        self.assertEqual([r["status"] for r in rows], ["malformed", "malformed"])


if __name__ == "__main__":
    unittest.main()
