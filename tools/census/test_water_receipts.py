"""Synthetic recording and T0 evidence. No boot or mounted data required."""

import csv
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .water_receipts import audit_water
else:
    from water_receipts import audit_water


FRAME = "frame=FrameGeneration { owner: 11, epoch: 2, slot: 1, generation: 61 }"
BATCH = (f"SkylineVice observed water wet batch recorded: {FRAME} "
         "tickets=Some((b3, 10)) epoch=7 records=4 dispatches=19 barriers=12")
T0 = f"SkylineVice observed water T0 dependency: {FRAME} ticket=0x10 epoch=7 outputs=4"


class WaterReceipts(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def audit(self, *texts):
        paths = []
        for i, text in enumerate(texts):
            path = self.root / f"boot{i}.err"
            path.write_bytes(text.encode())
            paths.append(path)
        summary = audit_water(self.root, paths)
        with (self.root / "water_receipts.tsv").open(encoding="utf-8", newline="") as src:
            return summary, list(csv.DictReader(src, delimiter="\t"))

    def test_interleaved_tickets_and_joined_lines(self):
        other = BATCH.replace("b3, 10", "c4, af").replace("19", "31")
        summary, rows = self.audit("prefix " + BATCH + other + "\r\n" +
                                   T0.replace("0x10", "0xaf") + " noise " + T0)
        self.assertEqual(summary["statuses"], {"recorded": 2, "paired": 2})
        self.assertEqual([r["ticket"] for r in rows], ["0x10", "0xaf", "0xaf", "0x10"])
        self.assertEqual([r["dispatches"] for r in rows], ["19", "31", "31", "19"])
        self.assertEqual(rows[2]["batch_char_offset"], rows[1]["marker_char_offset"])
        self.assertEqual(rows[3]["batch_char_offset"], "7")
        self.assertEqual(rows[0]["input"], "0xb3")
        self.assertEqual(rows[3]["batch_line"], "1")
        self.assertEqual(rows[3]["line"], "2")
        self.assertEqual(rows[3]["log"], "boot0.err")

    def test_identity_requires_all_fields_including_output_ticket(self):
        changes = [("owner: 11", "owner: 12"), ("epoch: 2", "epoch: 3"),
                   ("slot: 1", "slot: 0"), ("generation: 61", "generation: 62"),
                   ("0x10", "0xb3"), ("epoch=7", "epoch=8"), ("outputs=4", "outputs=3")]
        summary, rows = self.audit("\n".join([BATCH] + [T0.replace(a, b) for a, b in changes]))
        self.assertEqual(summary["statuses"], {"recorded": 1, "unmatched": len(changes)})
        self.assertTrue(all(r["dispatches"] == "-" for r in rows[1:]))

    def test_only_unique_preceding_producers_in_the_same_log(self):
        summary, rows = self.audit(T0 + BATCH + T0 + BATCH + T0, T0)
        self.assertEqual([r["status"] for r in rows],
                         ["unmatched", "recorded", "paired", "recorded", "ambiguous", "unmatched"])
        self.assertEqual(summary["last_statuses"], {"unmatched": 1})
        self.assertEqual(summary["last_log"], "boot1.err")

    def test_malformed_markers_and_ticketless_batches_stay_visible(self):
        none = BATCH.replace("Some((b3, 10))", "None")
        bad = [BATCH.split("barriers=")[0], T0 + "bad", T0.replace("epoch=7", "epoch=4294967296"),
               BATCH.replace("b3, 10", "10, 10"), T0.split("ticket=")[0]]
        summary, rows = self.audit("\n".join([none, *bad, T0]), "wet packets=Ok([])")
        self.assertEqual(summary["statuses"], {"recorded": 1, "malformed": len(bad), "unmatched": 1})
        self.assertEqual(summary["last_statuses"], {})
        self.assertEqual(rows[0]["ticket"], "-")
        self.assertIn("observed water", rows[1]["detail"])

    def test_no_logs(self):
        summary, rows = self.audit()
        self.assertEqual(rows, [])
        self.assertEqual(summary, {"statuses": {}, "last_log": None, "last_statuses": {}})


if __name__ == "__main__":
    unittest.main()
