import csv
import os
import tempfile
import unittest
from pathlib import Path

if __package__:
    from . import boot_window, obligations
else:
    import boot_window, obligations


class CoverageTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)

    def test_interior_and_reordered_logs(self):
        paths = []
        for i, key in enumerate("azbc"):
            p = self.root / f"ps5-kyty-world{key}.log.err"
            p.touch()
            os.utime(p, (100 + i, 100 + i))
            paths.append(p.resolve())
        a, z, b, c = paths
        self.assertEqual(boot_window.window(a, b), [a, z, b])
        self.assertEqual(boot_window.check_window(paths), 4)
        for incomplete in ([a, b], [a, b, z, c], [c, a], [a, a, b], []):
            with self.assertRaises(ValueError):
                boot_window.check_window(incomplete)

    def test_stitched_partial_unknown_and_ambiguous(self):
        path = self.root / "current"
        path.write_text('CS1 errors=["a"] resolved=["b"]SkylineVice CS2 errors=[] resolved=[\nCS3\n')
        events = list(obligations.mentions([path]))
        self.assertEqual([x[2] for x in events], ["parsed", "malformed", "unparsed"])
        self.assertEqual(events[0][3], [("error", "a"), ("resolved", "b")])
        r = {"status": "binding", "origin": "a", "index": "0"}
        self.assertFalse(obligations.bind([r, dict(r, index="1")], events[0][3]))
        self.assertEqual(obligations.bind([r], events[0][3])["0"], [("error", "a")])

    def test_cross_member_ambiguity_and_substituted_selector(self):
        log = self.root / "run"
        log.write_text('CS7 errors=[] resolved=["USER[0] A10"]\n')
        p = dict(effect_id="0", effect="e", technique="t", technique_id="2",
                 variation="1", stages="5-7", **{"pass": "0"})
        r = dict(p, stage="5-7", status="binding", index="0", kind="StorageBuffer",
                 writable="false", dynamic="false", first_pc="8", origin="USER[0]")
        catalogs = {m: ({}, {("e", 0): p}) for m in ("init", "main")}
        evidence = [dict(p, member=m, current_prewarm="unknown", current_draw="unknown",
                         submit="unknown", completion="unknown", consumer="unknown", retirement="unknown")
                    for m in catalogs]
        def rows(path):
            return [r] if path.name == "bindings.tsv" else evidence
        result = obligations.audit(self.root, catalogs, rows, [log])
        self.assertEqual(result["ambiguous"], 1)
        with (self.root / "descriptor_obligations.tsv").open() as f:
            self.assertEqual([x["outcome"] for x in csv.DictReader(f, delimiter="\t")], ["unknown"] * 2)
        evidence[1] = evidence[0]
        with self.assertRaisesRegex(ValueError, "duplicate"):
            obligations.audit(self.root, catalogs, rows, [log])
