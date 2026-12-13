import csv
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .ripple_contract import audit_ripples
else:
    from ripple_contract import audit_ripples


FRAME = ("MV-06 legacy frame: ripple first=true next_latch=false third=true tail=false "
         "items=[0, 0, 0] vertices=[0, 0, 0] passes=[(0, 0, 42, 0), (1, 1, 42, 1), "
         "(2, 2, 42, 2), (3, 3, 42, 3), (4, 4, 42, 4)] targets=[] missing "
         '["target +8028: missing color view +8028"]')


class RippleContract(unittest.TestCase):
    def scan(self, text):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "main").mkdir()
            (root / "main/passes.tsv").write_text(
                "effect_id\ttechnique_id\ttechnique\tvariation\tpass\tstages\n" +
                "".join(f"42\t{i}\tRipple{i}\t0\t{i}\t0-{144+i},1-{295+i}\n" for i in range(5)),
                encoding="utf-8")
            log = root / "boot.err"
            log.write_text(text, encoding="utf-8")
            totals = audit_ripples(root, [log])
            with (root / "ripple_contract.tsv").open(encoding="utf-8", newline="") as stream:
                rows = list(csv.DictReader(stream, delimiter="\t"))
            self.assertEqual(len(rows), totals["rows"])
            self.assertTrue(all(row["execution"] == "unknown" for row in rows))
            return totals, rows

    def test_empty_lists_still_require_rectangle_before_optional_arm(self):
        totals, rows = self.scan("failure: " + FRAME)
        self.assertEqual(totals, dict(events=1, rows=7, unparsed=0))
        self.assertEqual([r["action"] for r in rows],
                         ["draw", "bind_only", "mips", "bind_only", "draw", "bind_only", "mips"])
        self.assertEqual([r["slot"] for r in rows], ["0", "1", "-", "2", "4", "3", "-"])
        rect = rows[4]
        self.assertEqual((rect["operation"], rect["target"], rect["stages"]),
                         ("rectangle", "+8028", "0-148,1-299"))
        self.assertIn("missing color view", rect["evidence"])
        self.assertEqual(rows[-1]["target"], "+8028")

    def test_conditional_steps_and_unknown_tail(self):
        frame = (FRAME.replace("first=true", "first=false").replace("third=true", "third=false")
                 .replace("tail=false", "tail=true").replace("items=[0, 0, 0]", "items=[0, 1, 0]")
                 .replace("vertices=[0, 0, 0]", "vertices=[0, 6]")
                 .replace("(0, 0, 42, 0), (1, 1, 42, 1), ", "").replace("(3, 3, 42, 3), ", ""))
        _, rows = self.scan(frame)
        self.assertEqual([r["operation"] for r in rows], ["items", "rectangle", "mips", "tail"])
        self.assertEqual(rows[0]["action"], "draw")
        self.assertEqual(rows[-1]["resolution"], "unresolved")

    def test_keep_malformed_and_repeated_events(self):
        totals, rows = self.scan("ripple first=truncated" + FRAME + FRAME)
        self.assertEqual(totals, dict(events=3, rows=15, unparsed=1))
        self.assertEqual(len({r["offset"] for r in rows}), 3)

    def test_unmatched_missing_and_ambiguous_selectors(self):
        _, rows = self.scan(FRAME.replace("(0, 0, 42, 0), ", "")
                            .replace("(1, 1, 42, 1)", "(1, 1, 41, 1)")
                            .replace("(2, 2, 42, 2)", "(2, 2, 42, 2), (2, 2, 42, 2)")
                            .replace("(4, 4, 42, 4)", "(4, 3, 42, 4)") + " stream 1: unavailable")
        self.assertEqual([rows[i]["resolution"] for i in (0, 1, 3, 4)],
                         ["unlinked", "unmatched", "ambiguous", "mismatch"])
        self.assertEqual(rows[3]["action"], "unknown")

    def test_recorded_totals_do_not_prove_completion(self):
        record = (" recorded frame=FrameGeneration { owner: 1, epoch: 5, slot: 1, generation: 3 }"
                  " command=0xff draws=3 blits=10")
        event = FRAME.split(" missing ")[0].replace("items=[0, 0, 0]", "items=[0, 2, 0]")
        for suffix, result in [(record, "counts_match"), (record.replace("draws=3", "draws=2"), "mismatch"),
                               (record.replace("blits=10", "blits=5"), "mismatch"),
                               (record + record, "ambiguous"), ("", "unknown")]:
            _, rows = self.scan(event + suffix)
            self.assertEqual({row["recording"] for row in rows}, {result})
