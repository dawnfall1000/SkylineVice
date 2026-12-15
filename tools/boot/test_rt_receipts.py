import unittest

from rt_receipts import summarize


def receipt(event, scene=0, serial=1, owner=1, epoch=1286, slot=2, generation=427):
    return (f"SkylineVice RT {event} scene={scene} serial={serial} "
            f"frame=FrameGeneration {{ owner: {owner}, epoch: {epoch}, "
            f"slot: {slot}, generation: {generation} }}\n")


class RtReceipts(unittest.TestCase):
    def test_interrupted_log_writes_are_visible_without_inventing_a_match(self):
        result = summarize([receipt("submitted").split(", generation:")[0] + "other log line",
                            receipt("retired")])
        self.assertEqual(result["incomplete_records"], 1)
        self.assertEqual(result["unmatched_retired"], 1)
        self.assertEqual(result["retired"], 0)

    def test_interleaved_scenes_with_same_serial(self):
        result = summarize(iter([
            "[arena] " + receipt("submitted", scene=1),
            receipt("submitted"),
            "064137D0 RT scene 0 Vulkan primary TLAS recorded instances=483\n",
            receipt("retired"),
            receipt("retired", scene=1),
        ]))
        self.assertEqual(result["submitted"], 2)
        self.assertEqual(result["retired"], 2)
        self.assertEqual(result["pending"], 0)
        self.assertEqual(result["unmatched_retired"], 0)
        self.assertEqual(result["multi_scene_frames"], 1)
        self.assertEqual(result["last_multi_scene"], {
            "owner": 1, "epoch": 1286, "slot": 2, "generation": 427, "scenes": [0, 1],
        })

    def test_every_submission_in_frame_must_retire(self):
        result = summarize([
            receipt("submitted"), receipt("retired"),
            receipt("submitted", scene=1), receipt("retired", scene=1),
            receipt("submitted", scene=1, serial=2),
        ])
        self.assertEqual(result["pending"], 1)
        self.assertEqual(result["multi_scene_frames"], 0)
        self.assertIsNone(result["last_multi_scene"])

    def test_retirement_requires_every_identity_field(self):
        for field, value in dict(scene=1, serial=2, owner=2, epoch=1287, slot=0, generation=428).items():
            with self.subTest(field=field):
                result = summarize([receipt("submitted"), receipt("retired", **{field: value})])
                self.assertEqual(result["retired"], 0)
                self.assertEqual(result["pending"], 1)
                self.assertEqual(result["unmatched_retired"], 1)

    def test_separate_epochs_do_not_form_a_multi_scene_frame(self):
        result = summarize([
            receipt("submitted"), receipt("submitted", scene=1, epoch=1287),
            receipt("retired", scene=1, epoch=1287), receipt("retired"),
        ])
        self.assertEqual(result["retired"], 2)
        self.assertEqual(result["multi_scene_frames"], 0)
        self.assertIsNone(result["last_multi_scene"])

    def test_early_retirement_does_not_complete_later_submission(self):
        result = summarize([receipt("retired"), receipt("submitted")])
        self.assertEqual(result["unmatched_retired"], 1)
        self.assertEqual(result["pending"], 1)
        self.assertEqual(result["retired"], 0)

    def test_duplicate_receipts_cannot_complete_sibling_scene(self):
        result = summarize([
            receipt("submitted"), receipt("submitted"), receipt("submitted", scene=1),
            receipt("retired"), receipt("retired"),
        ])
        self.assertEqual(result["duplicate_submissions"], 1)
        self.assertEqual(result["duplicate_retirements"], 1)
        self.assertEqual(result["retired"], 1)
        self.assertEqual(result["pending"], 1)
        self.assertEqual(result["multi_scene_frames"], 0)


if __name__ == "__main__":
    unittest.main()
