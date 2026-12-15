import hashlib
import json
from pathlib import Path
import struct
import tempfile
import unittest
from unittest.mock import patch

if __package__:
    from . import map_probes as probes
else:
    import map_probes as probes


def entry(va, kind="site", name=None):
    return {"id": name or f"{kind}.{va}", "kind": kind,
            "addresses": {probes.BUILD: {"va": f"0x{va:08X}"}}}


class MapProbes(unittest.TestCase):
    def setUp(self):
        image = bytearray(0x4000)
        struct.pack_into("<Q", image, 32, 64)
        struct.pack_into("<HH", image, 54, 56, 2)
        # Execute-only text, a zero-fill tail, and separate non-executable data.
        struct.pack_into("<II6Q", image, 64, 1, 1, 0x1000, 0, 0, 0x2000, 0x3000, 1)
        struct.pack_into("<II6Q", image, 120, 1, 6, 0x3000, 0x4000, 0, 0x1000, 0x1000, 1)
        self.elf = bytes(image)
        self.sha = hashlib.sha256(self.elf).hexdigest()
        self.enterContext(patch.object(probes, "SHA", self.sha))
        self.data = {"builds": [{"id": probes.BUILD, "sha256": self.sha}], "entries": []}

    def test_digest_and_build_checks(self):
        with self.assertRaisesRegex(ValueError, "digest"):
            probes.plan(self.data, self.elf + b"x")
        self.data["builds"] *= 2
        with self.assertRaisesRegex(ValueError, "build"):
            probes.plan(self.data, self.elf)
        self.data["builds"] = [{"id": probes.BUILD, "sha256": "stale"}]
        with self.assertRaisesRegex(ValueError, "build"):
            probes.plan(self.data, self.elf)

    def test_deterministic_balanced_separated_batches(self):
        addresses = list(range(22)) + list(range(40, 8000, 4))
        self.data["entries"] = [entry(va) for va in addresses]
        files, index = probes.plan(self.data, self.elf)
        self.data["entries"].reverse()
        self.assertEqual((files, index), probes.plan(self.data, self.elf))
        seen = []
        for lines in files.values():
            self.assertTrue(1 <= len(lines) <= 64)
            sites = [int(line.split()[1].split(":")[1], 16) for line in lines]
            self.assertTrue(all(b - a >= 32 for a, b in zip(sites, sites[1:])))
            seen.extend(sites)
        self.assertEqual(sorted(seen), addresses)

    def test_dense_cluster_and_exactly_32_bytes(self):
        self.data["entries"] = [entry(i) for i in [0, 31, 32, 63]]
        files, index = probes.plan(self.data, self.elf)
        self.assertEqual(len(files), 2)
        self.assertEqual(index[0][3], index[2][3])
        self.assertNotEqual(index[0][3], index[1][3])
        self.assertEqual(len(probes.plan(self.data, self.elf, 1)[0]), 4)
        for invalid in [0, 65]:
            with self.assertRaises(ValueError):
                probes.plan(self.data, self.elf, invalid)

    def test_no_instruction_probe_for_data_or_zero_fill(self):
        self.data["entries"] = [entry(5, "data"), entry(0x2000), entry(0x4000, "table"),
                                entry(0x4010, "vtable"), entry(0x4020, "function")]
        files, index = probes.plan(self.data, self.elf)
        self.assertEqual(files, {})
        self.assertEqual([row[3] for row in index], ["not-executable"] * 5)

    def test_aliases_one_probe_per_location(self):
        self.data["entries"] = [entry(7), entry(7, "function")]
        files, index = probes.plan(self.data, self.elf)
        self.assertEqual(index[0][3], index[1][3])
        self.assertEqual(files[index[0][3]], [
            "map_00000007 main:00000007 limit=1 when=always chain rdi=rdi rsi=rsi rdx=rdx rcx=rcx r8=r8 r9=r9"
        ])
        self.data["entries"].append(entry(7))
        with self.assertRaisesRegex(ValueError, "duplicate"):
            probes.plan(self.data, self.elf)

    def test_unmapped(self):
        self.data["entries"] = [entry(0x3000)]
        with self.assertRaisesRegex(ValueError, "Unmapped"):
            probes.plan(self.data, self.elf)

    def test_generated_index_and_no_stale_shards(self):
        self.data["entries"] = [entry(1), entry(2, "data")]
        with tempfile.TemporaryDirectory() as work:
            root = Path(work)
            self.enterContext(patch.object(probes, "ELF", root / "input.elf"))
            self.enterContext(patch.object(probes, "MAP", root / "map.json"))
            probes.ELF.write_bytes(self.elf)
            probes.MAP.write_text(json.dumps(self.data), encoding="utf-8")
            output = root / "probes"
            probes.generate(output)
            self.assertEqual((output / "index.tsv").read_text().splitlines(), [
                "id\tva\tkind\tfile",
                "site.1\t00000001\tsite\tmap-0000.txt",
                "data.2\t00000002\tdata\tnot-executable",
            ])
            self.assertTrue((output / "map-0000.txt").is_file())
            with self.assertRaises(FileExistsError):
                probes.generate(output)


if __name__ == "__main__":
    unittest.main()
