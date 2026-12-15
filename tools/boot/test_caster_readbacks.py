import unittest

if __package__:
    from .caster_readbacks import PREFIX, report, summarize
else:
    from caster_readbacks import PREFIX, report, summarize


def caster(index, rows, details="program=effect=0x336 stages=[MESH_EXT:0-6682]"):
    return (f"{PREFIX}readback #{index} caster indirect rows [x,y,z] "
            f"(direct: [groups,0xd1ec7000,-1]) frame 529: {rows} | {details}\n")


class CasterReadbacks(unittest.TestCase):
    def test_registration_order_and_packet_exclusion(self):
        logs = [
            caster(71, "0:[2, 1, 1]"),
            caster(69, "0:[0, 3, 5] 1:[12, 1, 1]"),
            f"{PREFIX}readback #401 tree packet buffer words [4/row] frame 529: "
            "0:[4294967295, 0, 0, 0] | tree packet material=0x100\n",
            f"{PREFIX}readback #402 frame 529 NOT copied (after the last copied #401): 3 rows\n",
        ]
        frame = summarize(iter(logs))[529]
        self.assertEqual(frame.last, (71, 0))
        self.assertEqual(frame.maximum, (12, 3, 5))
        self.assertEqual(frame.copied, 3)
        self.assertEqual(frame.groups, (2, 1, 1))
        self.assertEqual(frame.stages, "MESH_EXT:0-6682")

    def test_sparse_packet_indices_keep_multiple_stages(self):
        details = ("stages=[skip]; stages=[skip]; "
                   "program=effect=0x336 stages=[MESH_EXT:0-6682, FRAGMENT:1-2271]")
        frame = summarize([caster(12, "0:[0, 1, 1] 2:[4, 1, 1]", details)])[529]
        self.assertEqual(frame.last, (12, 2))
        self.assertEqual(frame.stages, "MESH_EXT:0-6682, FRAGMENT:1-2271")
        self.assertEqual(frame.copied, 2)

    def test_sentinels_and_invalid_rows(self):
        frame = summarize([
            caster(8, f"0:[8, {0xD1EC7000}, 3] 1:[4294967295, 4294967295, 4294967295]"),
            caster(9, "0:[1, 2] 1:[2, 3, 4, 5] 2:[3, 4294967295, 4]"),
        ])[529]
        self.assertIsNone(frame.last)
        self.assertIsNone(frame.maximum)
        self.assertEqual(frame.copied, 0)

    def test_markers_are_independent_and_grouped_per_frame(self):
        lines = [caster(71, "0:[2, 1, 1]")]
        for i, (frame, flag) in enumerate([(529, "true"), (529, "false"), (530, "false")]):
            lines.append(f"{PREFIX}caster completion marker #{i} frame {frame} reached={flag} word=0x0 | detail")
        lines.append(f"{PREFIX}frame 529 caster completion markers 1/2")
        first, second = report(lines)
        self.assertIn("last_registered_copy=#71 row=0", first)
        self.assertIn("markers_reached=1 markers_unreached=1", first)
        self.assertIn("last_registered_copy=none", second)
        self.assertIn("markers_reached=0 markers_unreached=1", second)
        self.assertIn("highest_reached_id=0 lowest_pending_id=1", first)
        self.assertIn("highest_reached_id=None lowest_pending_id=2", second)

    def test_registration_ids_can_overlap_without_implying_order(self):
        lines = [
            f"{PREFIX}caster completion marker #{index} frame 467 reached={flag} word=0x0"
            for index, flag in [(221, "false"), (173, "true"), (246, "true"), (199, "false")]
        ]
        self.assertIn("highest_reached_id=246 lowest_pending_id=199", next(report(lines)))


if __name__ == "__main__":
    unittest.main()
