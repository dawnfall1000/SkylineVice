import csv
from pathlib import Path
import tempfile
import unittest

if __package__:
    from . import native_failures as native
    from .coverage_receipt import open_questions, require_inventory
else:
    import native_failures as native
    from coverage_receipt import open_questions, require_inventory


class NativeFailures(unittest.TestCase):
    def test_unobserved_arms_duplicates_and_empty_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            src = repo / "crates/example/src"
            src.mkdir(parents=True)
            (src / "empty.rs").write_text("// bail!()", encoding="utf-8")
            (src / "stops.rs").write_text("""
                fn run() {
                    if false { anyhow::bail!("one"); } else { bail!("one"); }
                    x.context("why")?;
                    return Err(e);
                }
            """, encoding="utf-8")
            result = native.audit(repo, repo, native.sources(repo))
            self.assertEqual(result["files"], 2)
            self.assertEqual(result["kinds"], dict(bail=2, context=1, propagate=1, Err=1))
            with (repo / "native_failures.tsv").open(encoding="utf-8") as f:
                rows = list(csv.DictReader(f, delimiter="\t"))
            self.assertEqual(len({(r["start"], r["end"]) for r in rows}), 5)
            self.assertTrue(all(r["function"] == "run" and r["execution"] == "unknown" for r in rows))

    def test_cannot_drop_or_promote_an_inventory(self):
        summary = dict(report_sha256={"archive/" + n + ".tsv": "" for n in
                       ("native_sources", "native_failures", "payload_ledger", "mainview_branches")},
                       branches=dict(conditional=2, unconditional=1, extra_cases=3, edges=8, unresolved=0),
                       native=dict(files=2, kinds=dict(bail=3), sites=3, execution_verified=False),
                       shader_integrity=dict(stages=1, references=1),
                       payload=dict(stages=1, references=1, unreferenced=0, reachable=4, bytes=8,
                                    unresolved=4, gap=4, tail=0, failed=0),
                       families=dict(passes=1), producers=dict(unmapped=1), window_logs=1,
                       mainview=dict(transfers=dict(unlisted=3)), boundary=dict(uncovered=5))
        summary["open_questions"] = open_questions(summary)
        require_inventory(summary)
        for key, field, value in [("native", "execution_verified", True), ("branches", "edges", 4),
                                  ("payload", "tail", 4), ("open_questions", "uncovered_boundary", 0)]:
            with self.assertRaises(ValueError):
                require_inventory({**summary, key: {**summary[key], field: value}})
        for key in summary["report_sha256"]:
            with self.assertRaises(ValueError):
                require_inventory(dict(summary, report_sha256={k: "" for k in summary["report_sha256"] if k != key}))
