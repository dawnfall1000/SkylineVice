"""Fault injection for cross-report accounting, without title data."""
import csv
import hashlib
import json
import tempfile
import unittest
from pathlib import Path

if __package__:
    from . import coverage_matrix as matrix
else:
    import coverage_matrix as matrix


def rows(path):
    with path.open(encoding="utf-8") as f:
        yield from csv.DictReader(f, delimiter="\t")


class Matrix(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name) / "batch"
        self.root.mkdir()

    def write(self, name, data):
        p = self.root / name
        p.write_text(data, encoding="utf-8")
        return p

    def test_callback_before_pass_is_only_a_family_lead(self):
        family = ("main", "850", "water_micro_geom_renderer", "4", "WMG_RasterizeHW")
        old = self.write("old", "WMG_RasterizeHW\n")
        last = self.write("last", "unrelated\nwater scene needs native draw at 065143DD slot88=0x9062d9fd0 queues=[0, 0] patches=516 technique=4 colors=[]")
        self.assertEqual(matrix.producer_leads([old, last], {family}), {family: {2}})
        with self.assertRaises(ValueError):
            matrix.producer_leads([last], set())

    def test_family_keeps_unseen_sibling_and_rejects_replaced_pass(self):
        def selection(i):
            return dict(effect_id="2", technique_id="3", technique="water",
                        variation=str(i), stages=f"0-{i}")
        catalogs = {"main": ({}, {("fx", i): selection(i) for i in range(2)})}
        def rank(i):
            return dict(member="main", effect="fx", technique="water", variation=str(i),
                        stage_set=f"base:0-{i}", priority=str(i * 3), first_candidate="-",
                        gaps="reflection_refused" if i else "-", submit="unknown",
                        completion="unknown", consumer="unknown", retirement="unknown",
                        **{"pass": str(i)})
        def scan(*entries):
            return matrix.technique_families(self.root, catalogs, lambda _: entries)
        summary = scan(rank(1), rank(0))
        self.assertEqual(summary["affected_families"]["reflection_refused"], 1)
        family, = rows(self.root / "technique_families.tsv")
        self.assertEqual(family["passes"], "0,1")
        self.assertEqual(family["lead_passes"], "0")
        self.assertIn("reflection_refused=1", family["affected_passes"])
        self.assertIn("completion_unknown=0,1", family["affected_passes"])
        for bad in [(rank(0),), (rank(1), rank(1)), (rank(0), dict(rank(1), variation="0"))]:
            with self.assertRaises(ValueError):
                scan(*bad)

    def test_tessellation_keeps_unpaired_variants_and_only_ranks_same_log_bins(self):
        def entry(name, stage, kind, variation="0"):
            return None, dict(technique=name, variation=variation, stages=stage, kind=kind)

        draw = ("main", "fx", "9")
        setup = ("main", "fx", "18")
        flush = ("main", "meshlet_tessellation", "1")
        passes = {
            draw: entry("drawTessellatedMeshlets", "0-1", "fast_launch"),
            setup: entry("drawtessellatedsetup", "5-2", "compute"),
            flush: entry("BuildTessellationGroups", "5-674", "compute", "1"),
            ("main", "fx", "20"): entry("drawtessellatedsetup", "5-2", "compute", "2"),
            ("main", "other", "9"): entry("drawtessellatedmeshlets", "0-1", "fast_launch"),
        }
        start = "observed meshlet material recorded: fx CS2 pass=18 bin=3 first=0 groups=7\n"
        end = ("observed meshlet flush recorded: CS674 first bin=2 bins=2 groups=1\n"
               "native model phase 2 refused: model mesh tier 12 needs the indirect producer\n")

        def scan(*texts):
            return matrix.tessellation(self.root, [self.write(str(i), t) for i, t in enumerate(texts)], passes)

        counts, leads = scan(start + end)
        self.assertEqual(leads, {draw, setup, flush})
        self.assertEqual((counts["paired"], counts["missing_draw"], counts["missing_setup"]), (1, 1, 1))
        self.assertTrue(all(r["generation_match"] == "unknown" for r in rows(self.root / "tessellation.tsv")))
        for case in [(start, end), (end + start,), (start.replace("bin=3", "bin=4") + end,)]:
            self.assertFalse(scan(*case)[1])
        passes["main", "fx", "21"] = passes[draw]
        self.assertEqual(scan(start + end)[0]["ambiguous"], 1)
        with self.assertRaisesRegex(ValueError, "wrong setup stage"):
            scan(start.replace("CS2", "CS3"))
        del passes[flush]
        with self.assertRaisesRegex(ValueError, "flush identity"):
            scan(start)

    def test_equal_totals_do_not_hide_missing_or_repeated_edges(self):
        expected = [("init", "5-3"), ("main", "5-3")]
        row = dict(member="init", stage="5-3")
        for actual in ([row, row], [row], [row, dict(member="main", stage="5-4")]):
            with self.assertRaises(ValueError):
                matrix.exact(expected, actual, "member stage", "edges")
        matrix.exact([expected[0]] * 2, [row, row], "member stage", "repeated")

    def test_stage_range_and_ambiguous_leads(self):
        old = self.write("old", "CS9")
        new = self.write("new", "CS7..9 PS2 CS7")
        counts, leads = matrix.mentions(self.root, [old, new], {"5-7": {"a", "b"}, "5-9": {"c"}})
        self.assertEqual(counts, {"unique_lead": 2, "ambiguous": 2, "unmapped": 2})
        self.assertEqual(leads, {"a": 2, "b": 2, "c": 1})
        self.assertEqual(len(list(rows(self.root / "shader_mentions.tsv"))), 6)
        with self.assertRaises(ValueError):
            matrix.mentions(self.root, [self.write("bad", "CS7..3")], {})

    def test_ui_is_member_specific_and_requires_the_pair(self):
        line = "sf-hal draw #1: fx technique 2.0 (key 0x20, row 0, pass 3, VS 0-5 / PS 1-7)"
        p = ("init:0-5,1-7", dict(technique_id="2", variation="0", stages="0-5,1-7"))
        key = ("init", "fx", "3")
        logs = [self.write("old", line), self.write("new", line + line)]
        self.assertEqual(matrix.ui_draws(self.root, logs, {key: p}), (3, {key: 2}))
        with self.assertRaises(ValueError):
            matrix.ui_draws(self.root, logs, {("main", "fx", "3"): p})
        for bad in (line[:-2], line.replace("1-7", "1-8")):
            with self.assertRaises(ValueError):
                matrix.ui_draws(self.root, [self.write("bad", bad)], {key: p})

    def test_preserve_ambiguity_and_repeats(self):
        self.write("all_handouts.tsv", "key\tfirst\trequests\tclassification\tstage_sets\tpass_candidates\n"
                   "k\t1\t2\tambiguous_stages\ta|b\t3\n")
        header = "arrival\tkey\toccurrence\tclassification\tstage_sets\n1\tk\t1\tambiguous_stages\ta|b\n"
        def run(last):
            self.write("request_order.tsv", header + last)
            return matrix.arrivals(self.root, rows, dict(keys=1, observed=1, requests=2),
                                   {"a": [1], "b": [2, 3]})
        expected = (1, "k", "ambiguous_stages")
        self.assertEqual(run("2\tk\t2\tambiguous_stages\ta|b\n"), {"a": expected, "b": expected})
        for last in ("", "2\tk\t1\tambiguous_stages\ta|b\n", "2\tk\t2\tambiguous_stages\ta\n"):
            with self.assertRaises(ValueError):
                run(last)

    def test_walk_rejects_replaced_root_even_with_matching_totals_and_hash(self):
        tables = [self.write(f"{name}.tsv", "") for name in ("edges", "addresses", "frontier")]
        tables.append(self.write("walk.tsv", "image\troot\tkind\nstock\t1\treturn\nstaged\t2\treturn\n"))
        self.write("boundary.json", json.dumps(dict(
            walk=dict(roots=1, images={k: {"return": 1} for k in ("stock", "staged")}),
            report_sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in tables})))
        with self.assertRaisesRegex(ValueError, "walk inventories"):
            matrix.boundary(self.root, rows)

    def test_stale_stage_and_omitted_uncovered(self):
        self.assertEqual(matrix.boundary(self.root, rows)["status"], "unscanned")
        stage = self.root.with_name("batch-stage") / "retail.exe"
        stage.parent.mkdir()
        stage.write_bytes(b"stage")
        paths = [self.write("edges.tsv", "caller\tsite\ttarget\tkind\tstatus\nA\tB\tC\tcall\tUNCOVERED\n"),
                 self.write("addresses.tsv", ""), self.write("frontier.tsv", "")]
        self.write("boundary.json", json.dumps(dict(
            staged_sha256=hashlib.sha256(stage.read_bytes()).hexdigest(),
            statuses=dict(UNCOVERED=1), additional_candidates=0, address_candidates={},
            report_sha256={p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})))
        header = "caller\tcall_site\tcallee\tkind\n"
        self.write("uncovered.tsv", header)
        with self.assertRaisesRegex(ValueError, "missing"):
            matrix.boundary(self.root, rows)
        self.write("uncovered.tsv", header + "A\tB\tC\tcall\n")
        self.assertEqual(matrix.boundary(self.root, rows)["uncovered"], 1)
        stage.write_bytes(b"new")
        with self.assertRaisesRegex(ValueError, "staged PE"):
            matrix.boundary(self.root, rows)


if __name__ == "__main__":
    unittest.main()
