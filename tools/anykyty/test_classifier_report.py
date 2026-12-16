"""Cross-check AnyKyTy classifier log validation and redaction."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).parent))
from classifier_report import SEMANTICS, summarize
from classifier_capture import commands


def sample(stage):
    ids = dict(B619=0xa11, A623=0xa21, A624=0xa25, B627=0xa31, D122=0x24d, D124=0x255, D125=0x259)
    slots = {name: dict(hash=hash_value, id=ids[name], index=ids[name] >> 2, record=0)
             for name, hash_value in SEMANTICS.items()}
    return dict(stage=stage, ctx=0x114411, owner=0x115511, gate=2, slots=slots)


def report(*rows):
    return summarize("SVSLOT " + json.dumps(row) for row in rows)


class CaptureTests(unittest.TestCase):
    def test_dynamic_indices_and_redaction(self):
        row = sample(124)
        row["slots"]["D124"]["record"] = 0x11223344
        summary = report(sample(123), row)
        self.assertEqual(summary[123]["slots"]["D124"]["indices"], [149])
        self.assertEqual(summary[124]["slots"]["D124"]["distinct_nonzero"], 1)
        self.assertEqual(summary[124]["tail_enabled"], 0)
        self.assertNotIn(str(0x11223344), json.dumps(summary))

    def test_incomplete_or_corrupt_samples(self):
        with self.assertRaises(ValueError):
            report(sample(123))
        for field, value in (("hash", 0), ("id", 1), ("index", 124), ("record", None)):
            row = sample(123)
            row["slots"]["D124"][field] = value
            with self.assertRaises(ValueError):
                report(row, sample(124))
        with self.assertRaises(ValueError):
            summarize(["SVSLOT_ERROR missing semantic"])

    def test_probe_addresses(self):
        text = "\n".join(commands(0x3f0000))
        for site in ("0x683bdd9", "0x683c53d"):
            self.assertIn(site, text)


if __name__ == "__main__":
    unittest.main()
