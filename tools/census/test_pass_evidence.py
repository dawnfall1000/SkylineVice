import csv
from pathlib import Path
import tempfile
import unittest

if __package__:
    from .pass_evidence import write_evidence
else:
    from pass_evidence import write_evidence


class Evidence(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.key = ("effect", 0)
        row = dict(stages="5-1", kind="compute", primary="lowered", fragment="-",
                   technique_id="0", variation="0")
        self.catalogs = {m: ({"5-1": {"state": "ready"}}, {self.key: row})
                         for m in ("init", "main")}
        self.decode = [dict(member=m, stage="5-1", status="unclaimed") for m in self.catalogs]

    def run_scan(self):
        write_evidence(self.root, self.catalogs, self.decode, {},
                       {self.key: [("meshlet_recorded", "old", 5)]},
                       {self.key: [("built", "new", 1), ("failed", "new", 9)]},
                       [Path("old"), Path("new")])
        with (self.root / "pass_evidence.tsv").open() as f:
            return list(csv.DictReader(f, delimiter="\t"))

    def test_isolation(self):
        init, main = self.run_scan()
        self.assertEqual(init["current_prewarm"], "unknown")
        self.assertEqual(main["current_prewarm"], "built,failed")
        self.assertEqual(main["current_draw"], "unknown")
        self.assertEqual(main["gaps"], "unclaimed")
        for field in ("submit", "completion", "consumer", "retirement"):
            self.assertEqual(main[field], "unknown")

    def test_missing_and_duplicate(self):
        self.decode.pop()
        with self.assertRaises(ValueError):
            self.run_scan()
        self.decode *= 2
        with self.assertRaises(ValueError):
            self.run_scan()

    def test_independent_failures(self):
        p = self.catalogs["main"][1][self.key]
        p.update(kind="fast_launch", primary="refused", fragment="refused")
        self.assertEqual(set(self.run_scan()[1]["gaps"].split(",")),
                         {"generic_primary", "generic_fragment", "model_untested",
                          "proxy_untested", "unclaimed"})


if __name__ == "__main__":
    unittest.main()
