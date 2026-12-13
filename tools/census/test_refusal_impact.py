import csv
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .refusal_impact import write_refusals
else:
    from refusal_impact import write_refusals


class RefusalImpact(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.catalogs = {}
        for member in ("main", "init"):
            (self.root / member).mkdir()
            self.catalogs[member] = ({}, {})
            self.rows(member)

    def selection(self, member, ordinal, stages):
        catalog, passes = self.catalogs[member]
        for stage in stages:
            catalog[stage] = {"code_len": "48"}
        passes["water", ordinal] = {
            "effect_id": "4", "effect": "water", "pass": str(ordinal), "technique": "Main",
            "technique_id": "2", "variation": str(ordinal), "stages": ",".join(stages) or "-",
        }

    def rows(self, member, *refs):
        path = self.root / member / "bindings.tsv"
        with path.open("w", encoding="utf-8") as out:
            print("effect_id\tpass\tstage\tstatus\tindex\tkind\twritable\torigin\tdynamic\tfirst_pc\tdetail", file=out)
            for ordinal, stage, diagnostic in refs:
                if diagnostic is None:
                    print(4, ordinal, stage, "binding", 0, "Buffer", "false", "USER0", "false", 8, 1,
                          sep="\t", file=out)
                else:
                    print(4, ordinal, stage, "empty" if diagnostic == "-" else "refused",
                          *(["-"] * 6), diagnostic, sep="\t", file=out)

    def report(self):
        with (self.root / "refusal_impact.tsv").open(encoding="utf-8", newline="") as src:
            return list(csv.DictReader(src, delimiter="\t", quoting=csv.QUOTE_NONE))

    def test_exact_diagnostics_rank_by_passes_and_keep_members_distinct(self):
        a, b = 'unknown "op" 4', 'unknown "op" 5'
        self.selection("main", 0, ["0-1", "1-1", "5-3"])
        self.selection("main", 1, ["0-1", "1-1"])
        self.selection("init", 0, ["0-1"])
        self.rows("main", (0, "0-1", b), (0, "1-1", a), (0, "5-3", a),
                  (1, "0-1", b), (1, "1-1", a))
        self.rows("init", (0, "0-1", b))
        self.assertEqual(write_refusals(self.root, self.catalogs),
                         dict(diagnostics=2, passes=3, stages=4, techniques=2, references=6))
        first, second = self.report()
        self.assertEqual([first["detail"], second["detail"]], [b, a])
        self.assertEqual((first["passes"], first["stages"], first["techniques"], first["references"]),
                         ("3", "2", "2", "3"))
        self.assertEqual((second["passes"], second["stages"], second["techniques"], second["references"]),
                         ("2", "2", "1", "3"))
        self.assertEqual((second["effect"], second["variation"], second["stage"]), ("water", "0", "1-1"))

    def test_non_refusals_and_no_selector(self):
        self.selection("main", 0, ["0-1", "1-1"])
        self.selection("main", 1, [])
        self.rows("main", (0, "0-1", None), (0, "1-1", "-"))
        self.assertEqual(write_refusals(self.root, self.catalogs)["references"], 0)
        self.assertEqual(self.report(), [])

    def test_reject_stale_truncated_extra_and_malformed_references(self):
        self.selection("main", 0, ["0-1"])
        ref = (0, "0-1", "unknown")
        self.rows("main", ref)
        write_refusals(self.root, self.catalogs)
        for refs in ([], [ref, ref], [(1, "0-1", "unknown")], [(0, "0-2", "unknown")],
                     [(0, "0-1", "")], [(0, "0-1", "extra\tfield")]):
            self.rows("main", *refs)
            with self.subTest(refs=refs), self.assertRaises(ValueError):
                write_refusals(self.root, self.catalogs)
            self.assertFalse((self.root / "refusal_impact.tsv").exists())
        self.rows("main", ref)
        self.catalogs["main"][0].clear()
        with self.assertRaises(ValueError):
            write_refusals(self.root, self.catalogs)


if __name__ == "__main__":
    unittest.main()
