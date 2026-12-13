import csv
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .archive_raw import MEMBERS
    from .payload_ledger import audit
else:
    from archive_raw import MEMBERS
    from payload_ledger import audit


class PayloadLedger(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.tables = {"decode.tsv": [], "isa_ranges.tsv": []}
        self.catalogs = {}
        for member in ("main", "init"):
            key = dict(member=member, stage="0-0", sha256="d" * 64, status="claimed")
            stage = dict(name="VS_test", wrapper_start="3", wrapper_len="36")
            passes = {("test", 0): dict(stages="0-0,0-0")} if member == "main" else {}
            self.catalogs[member] = {"0-0": stage}, passes
            self.tables[member + "/isa.tsv"] = [
                dict(stage="0-0", sha256=key["sha256"], archive_code_start=str(MEMBERS[member][0] + 19),
                     length="20")]
            self.tables[member + "/references.tsv"] = [dict(stage="0-0", pass_count="2" if passes else "0")]
            self.tables["decode.tsv"].append(dict(key, code_span="16", reachable_bytes="8",
                                                   unreached_ranges="4:8,12:16", instructions="2", blocks="2"))
            self.tables["isa_ranges.tsv"].append(dict(key, payload_bytes="20", reachable_bytes="8",
                                                       unreached_span_bytes="8", tail_bytes="4", unresolved_bytes="0"))

    def check(self):
        return audit(self.root, self.catalogs, lambda p: self.tables[p.relative_to(self.root).as_posix()])

    def test_alias_zero_and_repeated_selectors(self):
        self.assertEqual(self.check(), dict(stages=2, references=2, unreferenced=1, bytes=40,
                                            reachable=16, unresolved=24, gap=16, tail=8, failed=0))
        with (self.root / "payload_ledger.tsv").open(encoding="utf-8") as src:
            rows = list(csv.DictReader(src, delimiter="\t"))
        self.assertEqual({r["member"]: r["references"] for r in rows}, {"main": "2", "init": "0"})
        self.assertEqual(rows[0]["intervals"], "0:4:reachable,4:8:gap,8:12:reachable,12:16:gap,16:20:tail")

    def test_failed_programs(self):
        for i, status in enumerate(("cfg_error", "decode_error")):
            self.tables["decode.tsv"][i].update(status=status, code_span="12" if i == 0 else "-",
                                                reachable_bytes="-", unreached_ranges="-", instructions="-", blocks="-")
            self.tables["isa_ranges.tsv"][i].update(status=status, reachable_bytes="0",
                                                     unreached_span_bytes="0", tail_bytes="0", unresolved_bytes="20")
        self.assertEqual(self.check()["failed"], 40)
        self.tables["decode.tsv"][0]["reachable_bytes"] = "4"
        with self.assertRaises(ValueError):
            self.check()

    def test_missing_duplicate_or_substituted_stage(self):
        for name, records in self.tables.items():
            for bad in (records[1:], records + records[:1], [dict(records[0], stage="1-0"), *records[1:]]):
                with self.subTest(table=name), self.assertRaises(ValueError):
                    self.tables[name] = bad
                    self.check()
            self.tables[name] = records

    def test_corrupt_rows_including_balanced_totals(self):
        for name, change in (
            ("isa_ranges.tsv", dict(tail_bytes="8", unreached_span_bytes="4")),
            ("isa_ranges.tsv", dict(sha256="c" * 64)),
            ("decode.tsv", dict(unreached_ranges="4:8,4:8")),
            ("decode.tsv", dict(unreached_ranges="4:8")),
            ("decode.tsv", dict(unreached_ranges="2:10")),
            ("main/isa.tsv", dict(archive_code_start=str(MEMBERS["main"][0] + 23))),
            ("main/references.tsv", dict(pass_count="1")),
            ("init/references.tsv", dict(pass_count="1")),
        ):
            old = self.tables[name][0]
            with self.subTest(table=name, change=change), self.assertRaises(ValueError):
                self.tables[name][0] = dict(old, **change)
                self.check()
            self.tables[name][0] = old
