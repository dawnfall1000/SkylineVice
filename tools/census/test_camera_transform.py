"""Exercise the camera census without a local retail image."""
import hashlib
import unittest
from unittest.mock import patch

if __package__:
    from . import camera_transform as camera
else:
    import camera_transform as camera


class CameraTransformTests(unittest.TestCase):
    def setUp(self):
        self.stock = {}
        self.stage = {
            camera.K_ENTRY + camera.SHIFT: camera.K_JUMP,
            camera.K_THUNK: camera.K_CODE,
        }
        self.cuts = []
        self.entries = {c.entry for c in camera.CUTS}
        for c in camera.CUTS:
            start = c.entry + camera.SHIFT
            original = bytes(c.end - c.entry)
            body = bytearray(original)
            offset = c.site - c.entry
            body[offset:offset + len(c.jump)] = c.jump
            self.stock[start] = original
            self.stage[start] = bytes(body)
            self.stage[c.thunk] = bytes(c.size)
            self.cuts.append(c._replace(
                stock=hashlib.sha256(original).hexdigest(),
                staged=hashlib.sha256(body).hexdigest(),
                digest=hashlib.sha256(self.stage[c.thunk]).hexdigest(),
            ))

    @staticmethod
    def reader(data):
        def read(at, n):
            for start, block in data.items():
                if start <= at < start + len(block):
                    return block[at - start:at - start + n]
            return b""
        return read

    def check(self, base=camera.BASE, stage=camera.STAGE, installed=True, unmapped=None):
        with patch.object(camera, "CUTS", self.cuts):
            return camera.reviewed_entries(
                base, stage, self.reader(self.stock), self.reader(self.stage),
                lambda p: None if p == unmapped else b".svtext", installed,
            )

    def test_shared_owner_and_image_identity(self):
        self.assertEqual(self.check(), self.entries)
        self.assertFalse(self.check(base="other"))
        self.assertFalse(self.check(stage="other"))
        self.assertFalse(self.check(installed=False))
        self.assertFalse(self.check(unmapped=camera.K_THUNK))
        for addr in self.stage:
            if addr in (camera.K_THUNK, camera.K_ENTRY + camera.SHIFT):
                with patch.dict(self.stage, {addr: self.stage[addr][:-1]}):
                    self.assertFalse(self.check())

    def test_changed_camera_body_or_continuation_loses_only_its_edges(self):
        for c in self.cuts:
            expected = self.entries - {c.entry}
            self.assertEqual(self.check(unmapped=c.thunk + c.size - 1), expected)
            for data, addr in ((self.stock, c.entry + camera.SHIFT),
                               (self.stage, c.entry + camera.SHIFT), (self.stage, c.thunk)):
                with patch.dict(data, {addr: data[addr][:-1] + b"\xff"}):
                    self.assertEqual(self.check(), expected)
