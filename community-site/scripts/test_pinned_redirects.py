"""Synthetic x86-64 control-flow fixtures for the pinned redirect scanner."""

import hashlib
import importlib.util
import struct
import unittest
from pathlib import Path
from unittest.mock import patch


spec = importlib.util.spec_from_file_location("pinned_redirects", Path(__file__).with_name("pinned-redirects.py"))
scanner = importlib.util.module_from_spec(spec)
spec.loader.exec_module(scanner)
VA = 0x1000
CELL = 0x3000
ENDBR = bytes.fromhex("f30f1efa")


def image(code):
    header = bytearray(256)
    header[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<Q", header, 32, 64)
    struct.pack_into("<HH", header, 54, 56, 2)
    struct.pack_into("<II6Q", header, 64, 1, 1, 256, VA, 0, len(code), 128, 1)
    struct.pack_into("<II6Q", header, 120, 1, 6, 256 + len(code), CELL, 0, 0, 8, 1)
    return bytes(header) + code


def collect(code, entries=None):
    elf = image(code)
    with patch.object(scanner, "SHA256", hashlib.sha256(elf).hexdigest()):
        return list(scanner.redirects(elf, entries or [dict(va=VA, kind="function")]))


class Redirects(unittest.TestCase):
    def test_exact_jump_addresses_in_both_directions(self):
        code = b"\xeb\x01\x90\xe9" + struct.pack("<i", -8)
        entries = [dict(va=VA + 3, kind="site"), dict(va=VA, kind="function")]
        self.assertEqual(collect(code, entries + entries), [[VA, "jump", VA + 3], [VA + 3, "jump", VA]])

    def test_endbr_with_direct_and_indirect_targets(self):
        self.assertEqual(collect(ENDBR + b"\xeb\x01\x90\xc3"), [[VA, "jump", VA + 7]])
        jump = ENDBR + b"\xff\x25" + struct.pack("<i", CELL - VA - 10)
        self.assertEqual(collect(jump), [[VA, "indirect-slot", CELL]])

    def test_slot_must_be_fully_mapped(self):
        for target in (CELL - 1, CELL + 1):
            self.assertEqual(collect(b"\xff\x25" + struct.pack("<i", target - VA - 6)), [])

    def test_no_nonredirects_or_truncated_branches(self):
        for code in ("e800000000c3", "7501ccc3", "90eb01ccc3", "ffe0", "ebfe", "e901", "eb40", "f30f1efa"):
            with self.subTest(code=code):
                self.assertEqual(collect(bytes.fromhex(code)), [])
        self.assertEqual(collect(bytes.fromhex("eb0190c3"), [dict(va=VA, kind="data")]), [])

    def test_digest_required(self):
        with self.assertRaisesRegex(ValueError, "digest"):
            list(scanner.redirects(image(b"\xc3"), []))


if __name__ == "__main__":
    unittest.main()
