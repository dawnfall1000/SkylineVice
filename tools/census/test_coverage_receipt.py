"""Synthetic coverage receipt fixtures. No game archive required."""

import hashlib
import json
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .coverage_receipt import build_manifest, seal_summary, verify, require_contracts
else:
    from coverage_receipt import build_manifest, seal_summary, verify, require_contracts


class ContractReceipt(unittest.TestCase):
    def test_equal_totals_do_not_mask_cross_log_or_stage_loss(self):
        per_log = {"one": {"lines": 2}, "two": {"lines": 3}}
        members = ["init", "main"]
        summary = {
            "producers": dict(execution_verified=False, passes=2, unmapped=2, linked=0, sites=0, mapped=0, non_pass=0),
            "ripples": dict(events=0, markers=0, rows=0, unparsed=0),
            "recordings": {"per_log": {"one": 0, "two": 0}, "events_by_status": {}, "execution_verified": False},
            "jobs": {"per_log": {"one": 0, "two": 0}, "events": 0},
            "writer_mentions": {"occurrences": 0},
            "obligations": {"passes": 2},
            "families": {"passes": 2, "families": 2},
            "manifest": {"logs": ["one"]},
            "runtime": {"inputs": per_log, "lines": 5, "companions": ["two"]},
            "operations": {"per_log": per_log},
            "report_sha256": {f"archive/{n}.tsv": "" for n in
                              ("payload_ledger", "producer_contract", "ripple_contract", "recording_order", "draw_events", "job_events", "writer_mentions", "descriptor_obligations", "compute_mentions", "coverage", "pass_evidence", "jobs", "image_gaps", "refusal_impact", "probe_failures", "stage_consumers", "technique_families", "binding_coverage", "operation_gaps", "writer_gaps", "init/bindings", "main/bindings")},
            "bindings": {m: {"binding": 1, "references": 1, "passes": 1} for m in members},
            "payload": dict(stages=2, references=2, bytes=8, reachable=4, unresolved=4,
                            gap=0, tail=4, failed=0, unreferenced=0),
            "shader_integrity": {"stages": 2, "references": 2},
            "refusal_impact": {"references": 0},
            **{m: {"stages": 1, "references": 1, "passes": 1} for m in members},
        }
        require_contracts(summary)
        with self.assertRaisesRegex(ValueError, "producer contract"):
            require_contracts(dict(summary, producers=dict(summary["producers"], unmapped=1)))
        with self.assertRaisesRegex(ValueError, "ripple contract"):
            require_contracts(dict(summary, ripples=dict(summary["ripples"], markers=1)))
        with self.assertRaisesRegex(ValueError, "recording order"):
            require_contracts(dict(summary, recordings={}))
        with self.assertRaisesRegex(ValueError, "per-log"):
            require_contracts(dict(summary, operations={"per_log": {"one": {"lines": 3}, "two": {"lines": 2}}}))
        summary["bindings"]["init"]["refused"] = 1
        with self.assertRaisesRegex(ValueError, "reflection totals"):
            require_contracts(summary)
        del summary["report_sha256"]["archive/writer_gaps.tsv"]
        with self.assertRaisesRegex(ValueError, "writer_gaps"):
            require_contracts(summary)


def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()


class CoverageReceipt(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        root = Path(tmp.name)
        self.batch = root / "batch"
        self.receipt = self.batch / "archive" / "verified.json"
        self.receipt.parent.mkdir(parents=True)
        self.archive = root / "shaders.rpf"
        self.logs = [root / "second.log", root / "first.log"]
        self.live = root / "live.tsv"
        self.reports = [self.batch / "model.tsv", self.receipt.parent / "coverage.tsv"]
        for path in [self.archive, *self.logs, self.live, *self.reports]:
            path.write_bytes(path.name.encode())
        self.inputs = {p: digest(p) for p in [*self.logs, self.live, self.reports[0]]}

    def manifest(self, **overrides):
        args = dict(batch=self.batch, archive=self.archive, logs=self.logs,
                    fingerprints=self.inputs, reports=self.reports)
        return build_manifest(**{**args, **overrides})

    def summary(self):
        return seal_summary({
            "manifest": self.manifest(),
            "routes": {"model": {"tested": 8, "passed": 3}},
            "sha256": digest(self.archive).hex(),
            "report_sha256": {p.relative_to(self.batch).as_posix(): digest(p).hex()
                              for p in self.reports},
        })

    def write(self, summary):
        self.receipt.write_text(json.dumps(summary, sort_keys=True), encoding="utf-8")

    def test_round_trip_including_external_inputs_and_order(self):
        summary = self.summary()
        manifest = summary["manifest"]
        self.assertEqual(manifest["logs"], [str(p.resolve()) for p in self.logs])
        self.assertEqual(manifest["reports"], ["model.tsv", "archive/coverage.tsv"])
        self.assertEqual(manifest["inputs"][str(self.live.resolve())], digest(self.live).hex())
        self.write(summary)
        verify(self.batch)
        manifest["logs"].reverse()
        self.write(summary)
        with self.assertRaises(ValueError):
            verify(self.batch)

    def test_archive_only_allows_no_logs(self):
        summary = self.summary()
        summary["manifest"] = self.manifest(logs=[], fingerprints={self.live: digest(self.live)})
        self.write(seal_summary(summary))
        verify(self.batch)

    def test_summary_seal_detects_edited_route_counts(self):
        source = self.summary()
        del source["summary_sha256"]
        source["counts"] = {2: 12, 10: 8}
        summary = seal_summary(source)
        self.assertNotIn("summary_sha256", source)
        self.write(summary)
        verify(self.batch)
        summary["routes"]["model"]["passed"] += 1
        self.write(summary)
        with self.assertRaisesRegex(ValueError, "summary_sha256 mismatch"):
            verify(self.batch)

    def test_missing_summary_seal(self):
        summary = self.summary()
        del summary["summary_sha256"]
        self.write(summary)
        with self.assertRaisesRegex(ValueError, "missing or invalid summary_sha256"):
            verify(self.batch)

    def test_duplicate_paths_missing_log_hash_and_empty_tables(self):
        alias = self.batch / ".." / self.logs[0].name
        for invalid in [dict(logs=[self.logs[0], alias]), dict(logs=[self.archive]),
                        dict(fingerprints={}), dict(reports=[]), dict(reports=self.reports * 2),
                        dict(fingerprints={**self.inputs, alias: digest(alias)})]:
            with self.subTest(invalid=invalid), self.assertRaises(ValueError):
                self.manifest(**invalid)

    def test_stale_or_missing_files(self):
        self.write(self.summary())
        for path in [self.archive, *self.logs, self.live, *self.reports]:
            with self.subTest(path=path):
                original = path.read_bytes()
                path.write_bytes(original + b"!")
                with self.assertRaisesRegex(ValueError, "stale"):
                    verify(self.batch)
                path.unlink()
                with self.assertRaisesRegex(ValueError, "missing"):
                    verify(self.batch)
                path.write_bytes(original)

    def test_missing_invalid_or_empty_manifest(self):
        for value in [None, {}, [], "invalid", {"reports": []}]:
            summary = self.summary()
            if value is None:
                del summary["manifest"]
            else:
                summary["manifest"] = value
            self.write(summary)
            with self.subTest(value=value), self.assertRaises(ValueError):
                verify(self.batch)

    def test_hash_and_report_set_must_match(self):
        for key in ["missing", "extra", "conflict", "bad_hash", "bad_archive"]:
            summary = self.summary()
            hashes = summary["report_sha256"]
            if key == "missing":
                del hashes["archive/coverage.tsv"]
            elif key == "extra":
                hashes["extra.tsv"] = "0" * 64
            elif key == "conflict":
                hashes["model.tsv"] = "0" * 64
            elif key == "bad_hash":
                hashes["archive/coverage.tsv"] = None
            else:
                del summary["sha256"]
            self.write(summary)
            with self.subTest(case=key), self.assertRaises(ValueError):
                verify(self.batch)

    def test_report_escape_or_noncanonical_key(self):
        with self.assertRaises(ValueError):
            self.manifest(reports=[self.batch / ".." / "live.tsv"])
        for key in ["../live.tsv", str(self.live.resolve()), "archive/../model.tsv",
                    "archive\\coverage.tsv", "archive//coverage.tsv"]:
            summary = self.summary()
            summary["manifest"]["reports"] = [key]
            summary["report_sha256"] = {key: digest(self.live).hex()}
            self.write(summary)
            with self.subTest(key=key), self.assertRaises(ValueError):
                verify(self.batch)

    def test_duplicate_json_key(self):
        raw = json.dumps(self.summary())
        self.receipt.write_text('{"manifest": {},' + raw[1:], encoding="utf-8")
        with self.assertRaisesRegex(ValueError, "duplicate JSON key"):
            verify(self.batch)


if __name__ == "__main__":
    unittest.main()
