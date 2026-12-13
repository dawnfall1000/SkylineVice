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
        audit_patches(self.root, logs)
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


if __name__ == "__main__":
    unittest.main()
