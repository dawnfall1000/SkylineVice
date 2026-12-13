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

    def test_optional_grid_requires_earlier_same_frame_water(self):
        grid = ("WMG_RasterizeOrthographic pass 27 VS6779 PS6836 recorded frame=" + FRAME +
                " command=0x9 extent=Extent2D { width: 256, height: 256 }"
                " target=[0x1234] format=R16_SFLOAT instances=516")
        prefix = RESET + DEPTH + WATER
        self.assertEqual(self.audit(prefix + grid), {"ordered_recording": 4})
        self.assertEqual(self.audit(RESET + DEPTH + grid + WATER), {"out_of_order": 4})
        self.assertEqual(self.audit(prefix, grid), {"ordered_recording": 3, "incomplete": 1})
        self.assertEqual(self.audit(grid.replace("516", "0")), {"unrecognized": 1})

    def test_separate_domains(self):
        self.assertEqual(self.audit(RESET + DEPTH, WATER), {"incomplete": 3})
        for field in ("owner: 1", "epoch: 1210", "generation: 403", "slot: 1"):
            self.assertEqual(self.audit(RESET + DEPTH + WATER.replace(field, field + "2")),
                             {"incomplete": 3})

    def test_variant_and_truncation(self):
        self.assertEqual(self.audit(RESET + DEPTH + WATER.replace("6826", "6827")),
                         {"incomplete": 2, "unrecognized": 1})
        self.assertEqual(self.audit(DEPTH[:-1]), {"unrecognized": 1})
