import hashlib
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

if __package__:
    from .coverage_receipt import seal_summary
    from .extract_shader import MEMBERS, extract
else:
    from coverage_receipt import seal_summary
    from extract_shader import MEMBERS, extract


class Extraction(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.batch = Path(temp.name)
        self.archive = self.batch / "shaders.rpf"
        self.archive.write_bytes(b"headCODEtail")
        self.output = self.batch / "shader.bin"
        self.key = "archive/main/isa.tsv"
        self.index = self.batch / self.key
        self.index.parent.mkdir(parents=True)
        self.receipt = self.batch / "archive/verified.json"
        bounds = patch.dict(MEMBERS, main=(4, 4))
        bounds.start()
        self.addCleanup(bounds.stop)
        self.digest = hashlib.sha256(b"CODE").hexdigest()
        self.prepare()

    def prepare(self, start=4, length=4, repeat=1, digest=None):
        row = f"1-299\t{start}\t{length}\t{digest or self.digest}\n"
        self.index.write_bytes(("stage\tarchive_code_start\tlength\tsha256\n" + row * repeat).encode())
        self.receipt.write_text(json.dumps(seal_summary({
            "sha256": hashlib.sha256(self.archive.read_bytes()).hexdigest(),
            "report_sha256": {self.key: hashlib.sha256(self.index.read_bytes()).hexdigest()},
        })), encoding="utf-8")

    def run_extract(self):
        return extract(self.batch, "main", "1-299", self.archive, self.output)

    def reject(self, reason):
        with self.assertRaisesRegex(ValueError, reason):
            self.run_extract()
        self.assertFalse(self.output.exists())

    def test_extract_and_preserve_existing(self):
        self.assertEqual(self.run_extract(), self.digest)
        self.assertEqual(self.output.read_bytes(), b"CODE")
        self.output.write_bytes(b"unrelated")
        with self.assertRaises(FileExistsError):
            self.run_extract()
        self.assertEqual(self.output.read_bytes(), b"unrelated")

    def test_identity_and_range(self):
        for repeat in (0, 2):
            self.prepare(repeat=repeat)
            self.reject("exactly one")
        for start, length in ((3, 4), (4, 5), (4, 0), (5, -1)):
            self.prepare(start, length)
            self.reject("range")
        self.prepare(digest="0" * 64)
        self.reject("payload")

    def test_verify_each_input(self):
        self.receipt.write_text("{}", encoding="utf-8")
        self.reject("unsealed")
        self.prepare()
        self.index.write_bytes(b"other")
        self.reject("stale shader index")
        self.prepare()
        self.archive.write_bytes(b"headCODEedit")
        self.reject("archive SHA-256")
