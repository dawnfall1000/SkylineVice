"""Synthetic ELF mapping cases for the Engine Map."""

import hashlib
import importlib.util
import struct
import unittest
from pathlib import Path
from unittest.mock import patch


spec = importlib.util.spec_from_file_location("pinned_locations", Path(__file__).with_name("pinned-locations.py"))
locations = importlib.util.module_from_spec(spec)
spec.loader.exec_module(locations)


def image(data_va=0x100, data_size=8):
    elf = bytearray(256)
    elf[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<Q", elf, 32, 64)
    struct.pack_into("<HH", elf, 54, 56, 3)
    # Header zero is not a load segment. The first load is execute-only and begins at VA zero.
    struct.pack_into("<II6Q", elf, 120, 1, 1, 256, 0, 0, 32, 32, 1)
    struct.pack_into("<II6Q", elf, 176, 1, 6, 288, data_va, 0, data_size, 40, 1)
    return bytes(elf) + bytes(range(40))


def collect(elf, *addresses):
    with patch.object(locations, "SHA256", hashlib.sha256(elf).hexdigest()):
        return locations.pinned_locations(elf, [{"va": va, "kind": "site"} for va in addresses])


class PinnedLocations(unittest.TestCase):
    def test_program_header_indices_zero_va_and_order(self):
        elf = image()
        self.assertEqual(collect(elf, 31, 0), [
            [31, 1, 0, 287, 1, hashlib.sha256(elf[287:288]).hexdigest()],
            [0, 1, 0, 256, 16, hashlib.sha256(elf[256:272]).hexdigest()],
        ])

    def test_file_and_zero_fill_do_not_mix(self):
        elf = image()
        self.assertEqual(collect(elf, 0x106, 0x108, 0x127), [
            [0x106, 2, 0x100, 294, 2, hashlib.sha256(elf[294:296]).hexdigest()],
            [0x108, 2, 0x100, None, 16, None],
            [0x127, 2, 0x100, None, 1, None],
        ])
        self.assertEqual(collect(image(data_size=0), 0x100), [[0x100, 2, 0x100, None, 16, None]])

    def test_rejects_ambiguous_mappings(self):
        for va in [8, 24]:
            with self.assertRaisesRegex(ValueError, "Ambiguous"):
                collect(image(data_va=20), va)

    def test_rejects_end_and_gap(self):
        for va in [32, 0x128]:
            with self.assertRaisesRegex(ValueError, "Unmapped"):
                collect(image(), va)

    def test_wrong_digest_and_truncated_load(self):
        with self.assertRaisesRegex(ValueError, "digest"):
            locations.pinned_locations(image(), [])
        with self.assertRaisesRegex(ValueError, "Invalid PT_LOAD"):
            collect(image()[:-1], 0)

    def test_no_implicit_numeric_conversions(self):
        for va in [False, 0.0, "0", None]:
            with self.assertRaisesRegex(ValueError, "Invalid Engine Map"):
                collect(image(), va)


if __name__ == "__main__":
    unittest.main()
