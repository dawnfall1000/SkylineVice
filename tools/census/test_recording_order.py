import tempfile
import unittest
from pathlib import Path

if __package__:
    from .recording_order import audit_recordings
else:
    from recording_order import audit_recordings

FRAME = "FrameGeneration { owner: 1, epoch: 1210, slot: 1, generation: 403 }"
RESET = "job82 weathering reset recorded " + FRAME
DEPTH = "job82 CS280 recorded [160, 90, 1] " + FRAME
WATER = ("WMG_RasterizeHW pass 12 VS6764 PS6826 recorded frame=" + FRAME +
         " command=0xff24e800d0 extent=Extent2D { width: 2560, height: 1440 }")


class RecordingOrder(unittest.TestCase):
    def audit(self, *streams):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            logs = []
            for i, stream in enumerate(streams):
                logs.append(root / str(i))
                logs[-1].write_text(stream, encoding="utf-8")
            report = audit_recordings(root, logs)
            self.assertFalse(report["execution_verified"])
            self.assertEqual(len((root / "recording_order.tsv").read_text().splitlines()),
                             1 + sum(report["per_log"].values()))
            return report["events_by_status"]

    def test_order_and_collisions(self):
        self.assertEqual(self.audit(RESET + DEPTH + WATER), {"ordered_recording": 3})
        self.assertEqual(self.audit(RESET + WATER + DEPTH), {"out_of_order": 3})
        self.assertEqual(self.audit(RESET + DEPTH + WATER + DEPTH), {"ambiguous": 4})

    def test_separate_domains(self):
        self.assertEqual(self.audit(RESET + DEPTH, WATER), {"incomplete": 3})
        for field in ("owner: 1", "epoch: 1210", "generation: 403", "slot: 1"):
            self.assertEqual(self.audit(RESET + DEPTH + WATER.replace(field, field + "2")),
                             {"incomplete": 3})

    def test_variant_and_truncation(self):
        self.assertEqual(self.audit(RESET + DEPTH + WATER.replace("6826", "6827")),
                         {"incomplete": 2, "unrecognized": 1})
        self.assertEqual(self.audit(DEPTH[:-1]), {"unrecognized": 1})
