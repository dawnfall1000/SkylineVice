import csv
import struct
import tempfile
import unittest
import zlib
from pathlib import Path

from blake3 import blake3

from scarlett_pipelines import classify, join, records, warm_entries
from scarlett_passes import passes


class ScarlettTests(unittest.TestCase):
    def test_catalog_namespaces_and_aliases(self):
        names = {"base/a/t/0@1:0-2,1-3", "base/b/t/0@4:0-2,1-3"}
        self.assertEqual(classify(names, "false", []), ("shared_stages", "base:0-2,1-3"))
        names.add("init/c/t/0@1:0-2,1-3")
        self.assertEqual(classify(names, "false", [])[0], "ambiguous_stages")
        self.assertEqual(classify(set(), "true", [])[0], "structure_builder")

    def test_compressed_container(self):
        blob = b"fixture"
        packed = zlib.compress(blob, wbits=-15)
        n = len(packed) + 12
        data = b"\x03PS\0\x32" + struct.pack("<4I", n, 0xddce7, n, len(blob)) + packed
        self.assertEqual(list(records(data)), [(blake3(blob).hexdigest()[:16], "PS", "0x9", "0x32", 7)])
        with self.assertRaises(ValueError):
            list(records(data[:-1]))

    def test_effect_local_selectors_and_technique_offset(self):
        def word(n):
            return struct.pack("<I", n)
        stage = b"\x03VS\0\x32" + word(0) + bytes(156)
        data = (b"SGD5" + bytes(16) + word(1) + stage + bytes(20) + word(1)
                + b"\x02e\0" + word(0) + word(1) + bytes(24) + bytes(0x50 + 16)
                + word(1) + word(1 << 24 | 1 << 15) + word(2) + bytes(24)
                + b"\x01" + bytes(23) + bytes(20) + word(2) + b"t\0")
        self.assertEqual(list(passes(data, 0)), [(("e", "t", 0), 1, [("0-0", "VS", "?")])])

    def test_evidence_and_key_validation(self):
        with tempfile.TemporaryDirectory() as root:
            d = Path(root)
            digest = "f" * 16
            key = blake3(("pixel" + digest + "state").encode()).hexdigest()[:32]
            (d/"idx").write_text("hash\tname\n" + digest + "\tPS\n")
            row = f"{key}\tfalse\tpixel={digest}\tstate\n"
            (d/"trace").write_text(row * 2)
            (d/"draws").write_text("unrelated\n")
            (d/"warm").write_bytes(b"VICMAN01" + bytes(32) + bytes.fromhex(key) + bytes(16))
            join(d/"idx", d/"trace", d/"draws", d/"out", manifest=d/"warm")
            with (d/"out").open() as f:
                result, = csv.DictReader(f, delimiter="\t")
            self.assertEqual(result["warm_blob"], "0" * 32)
            self.assertEqual(result["draw_observed"], "0")
            (d/"trace").write_text(row.replace("state", "changed"))
            with self.assertRaises(ValueError):
                join(d/"idx", d/"trace", None, d/"bad")
            with self.assertRaises(ValueError):
                warm_entries(d/"idx")


if __name__ == "__main__":
    unittest.main()
