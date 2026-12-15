import csv
import io
import struct
import unittest

if __package__:
    from . import scene_window as scene
else:
    import scene_window as scene


class SceneWindow(unittest.TestCase):
    def test_bad_image_has_no_rows(self):
        stream = io.StringIO()
        with self.assertRaisesRegex(ValueError, "wrong build"):
            scene.collect(lambda va, size: bytes(size), stream, 1, 0)
        self.assertEqual(stream.getvalue(), "")

    def test_time_and_frame_domains_are_independent(self):
        frames = iter([23, 24, 25, 25])
        def read(va, size):
            if va == scene.FRAME:
                return struct.pack("<I", next(frames))
            if va == 0x0B9AAED8:
                return struct.pack("<240Q", 1, 2, *([0] * 238))
            if va == 0x0D79AE88:
                return struct.pack("<ff", 1, 0)
            if va == 0x0BF0D460:
                return struct.pack("<f", 0.75)
            return scene.SIGNATURES.get(va, bytes(size))

        stream = io.StringIO()
        scene.collect(read, stream, 2, 0)
        stream.seek(0)
        first, second = csv.DictReader(stream, delimiter="\t")
        self.assertEqual((first["frame"], first["frame_after"], first["crossed_frame"]), ("23", "24", "1"))
        self.assertEqual(second["crossed_frame"], "0")
        self.assertEqual(first["guest_recipes"], "2")
        self.assertEqual(first["guest_args"], "0")
        self.assertEqual(first["blur"], "0.75")
        self.assertEqual(first["ui"], "0.0")
        self.assertEqual(first["x"], "1.0")
        self.assertEqual(first["y"], "0.0")


if __name__ == "__main__":
    unittest.main()
