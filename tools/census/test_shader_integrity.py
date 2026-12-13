import hashlib
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .shader_integrity import check_consumers, write_failures
else:
    from shader_integrity import check_consumers, write_failures


class Integrity(unittest.TestCase):
    def setUp(self):
        self.data = b"headcode"
        self.digest = hashlib.sha256(self.data[4:]).hexdigest()
        stage = {"state": "ready", "wrapper_start": "0", "wrapper_len": "8"}
        p = dict(effect="water", effect_id="1", technique_id="2", technique="water_draw",
                 variation="0", stages="0-1", primary="lowered", fragment="-", kind="other_ngg")
        self.catalogs = {"main": ({"0-1": stage}, {("water", i): dict(p, **{"pass": str(i)})
                                                 for i in range(2)})}
        self.tables = {
            "isa.tsv": [dict(stage="0-1", archive_code_start="4", length="4", sha256=self.digest)],
            "decode.tsv": [dict(member="main", stage="0-1", sha256=self.digest, status="claimed", detail="")],
            "stage_consumers.tsv": [dict(member="main", effect="water", technique="water_draw",
                                         variation="0", stage="0-1", sha256=self.digest, loader="ready",
                                         decode="claimed", detail="", **{"pass": str(i)}) for i in range(2)],
        }

    def check(self):
        return check_consumers(Path("."), self.catalogs, lambda path: self.tables[path.name],
                               self.data, {"main": (0, 8)})

    def test_equal_totals_do_not_hide_swaps(self):
        self.assertEqual(self.check()["references"], 2)
        r = self.tables["stage_consumers.tsv"][1]
        for field in ("variation", "technique", "sha256", "loader", "decode", "detail", "pass"):
            old = r[field]
            r[field] = "0" if field == "pass" else "different"
            with self.assertRaisesRegex(ValueError, "consumer"):
                self.check()
            r[field] = old

    def test_payload_and_wrapper(self):
        self.catalogs["main"][0]["0-1"]["wrapper_len"] = "7"
        with self.assertRaisesRegex(ValueError, "payload"):
            self.check()
        self.catalogs["main"][0]["0-1"]["wrapper_len"] = "8"
        self.data = b"headedit"
        with self.assertRaisesRegex(ValueError, "payload"):
            self.check()

    def test_shared_failures_separate_routes(self):
        with tempfile.TemporaryDirectory() as tmp:
            for p in self.catalogs["main"][1].values():
                p.update(primary="bad", fragment="bad", kind="fast_launch")
            tests = {k: dict(model="planned", proxy="bad") for k in self.catalogs["main"][1]}
            result = write_failures(Path(tmp), self.catalogs, tests)
            self.assertEqual(result, dict(diagnostics=3, passes=2, by_route=dict(primary=2, fragment=2, proxy=2)))
            self.assertEqual(len((Path(tmp) / "probe_failures.tsv").read_text().splitlines()), 4)


if __name__ == "__main__":
    unittest.main()
