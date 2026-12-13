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
        row = dict(effect_id="2", stages="5-1", kind="compute", primary="lowered", fragment="-",
                   technique_id="0", variation="0")
        self.catalogs = {m: ({"5-1": {"state": "ready"}}, {self.key: row})
                         for m in ("init", "main")}
        self.decode = [dict(member=m, stage="5-1", status="unclaimed") for m in self.catalogs]
        self.bindings = [dict(member=m, effect_id="2", effect="effect", **{"pass": "0"},
                              technique_id="0", variation="0", stages="5-1", bound_refs="0",
                              empty_refs="1", refused_refs="0", reflection="reflected",
                              native_ownership="no_descriptors") for m in self.catalogs]

    def run_scan(self):
        with (self.root / "binding_coverage.tsv").open("w", newline="") as out:
            writer = csv.DictWriter(out, self.bindings[0].keys(), delimiter="\t")
            writer.writeheader()
            writer.writerows(self.bindings)
        self.summary = write_evidence(self.root, self.catalogs, self.decode, {},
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

    def test_missing_and_duplicate_binding(self):
        self.bindings.pop()
        with self.assertRaisesRegex(ValueError, "missing binding"):
            self.run_scan()
        self.bindings *= 2
        with self.assertRaisesRegex(ValueError, "duplicate or unexpected"):
            self.run_scan()

    def test_swapped_identity(self):
        for field in ("member", "effect_id", "effect", "pass", "technique_id", "variation", "stages"):
            with self.subTest(field=field):
                old = self.bindings[1]
                self.bindings[1] = {**old, field: "99"}
                with self.assertRaisesRegex(ValueError, "unexpected binding"):
                    self.run_scan()
                self.bindings[1] = old

    def test_incomplete_and_unowned(self):
        self.decode[1]["status"] = "claimed"
        self.bindings[0].update(bound_refs="1", empty_refs="0", native_ownership="unknown")
        self.bindings[1].update(refused_refs="1", empty_refs="0", reflection="incomplete",
                                native_ownership="unknown")
        self.bindings.reverse()
        init, main = self.run_scan()
        self.assertEqual(init["gaps"], "native_ownership_unknown,unclaimed")
        self.assertEqual(main["gaps"], "native_ownership_unknown,reflection_refused")
        self.assertEqual(self.summary["counts"]["reflection_refused"], 1)
        self.assertEqual(self.summary["counts"]["native_ownership_unknown"], 2)
        self.bindings[0].update(reflection="reflected")
        with self.assertRaisesRegex(ValueError, "inconsistent binding"):
            self.run_scan()


if __name__ == "__main__":
    unittest.main()
