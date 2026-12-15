"""Synthetic pinned-build installer windows for the Engine Map."""

import hashlib
import importlib.util
import json
import struct
import unittest
from pathlib import Path
from unittest.mock import patch


spec = importlib.util.spec_from_file_location("stock_anchors", Path(__file__).with_name("stock-anchors.py"))
stock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stock)

VA = 0x10400
WINDOW = bytes(range(1, 13))


def image(content=WINDOW, flags=1, copies=1):
    elf = bytearray(256)
    elf[:6] = b"\x7fELF\x02\x01"
    struct.pack_into("<Q", elf, 32, 64)
    struct.pack_into("<HH", elf, 54, 56, copies)
    for i in range(copies):
        struct.pack_into("<II6Q", elf, 64 + i * 56, 1, flags, 256, VA, 0, len(content), 64, 1)
    return bytes(elf) + content + bytes(64)


def symbol(content=WINDOW, va=VA):
    return dict(va=hex(va), size=str(len(content)), stock_bytes=content.hex())


class StockAnchors(unittest.TestCase):
    def collect(self, elf, symbols=None, name="EnginePass", kind="function"):
        names = [dict(va=f"{VA:08X}", name=name, kind=kind)]
        with patch.object(stock, "SHA256", hashlib.sha256(elf).hexdigest()):
            return list(stock.stock_anchors(elf, names, symbols or [symbol()]))

    def test_exact_execute_only_window(self):
        rows = self.collect(image(), [symbol(), symbol()], kind="code")
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0]["va"], VA)
        self.assertEqual(rows[0]["type"], "stock-window")
        public = json.dumps(rows)
        for expected in [hashlib.sha256(WINDOW).hexdigest(), "12 bytes", "0x00010400", "retail-1.0-symbols.tsv"]:
            self.assertIn(expected, public)
        self.assertNotIn(WINDOW.hex(), public)

    def test_requires_pinned_build(self):
        with self.assertRaisesRegex(ValueError, "digest"):
            list(stock.stock_anchors(image(), [], []))

    def test_no_wrong_segment_or_mismatch(self):
        for elf in [image(flags=4), image(copies=2), image(WINDOW[:-1]), image(WINDOW[::-1])]:
            self.assertEqual(self.collect(elf), [])

    def test_conflicts_and_repeated_signatures(self):
        for other in [symbol(WINDOW[::-1]), symbol(va=VA + 16)]:
            self.assertEqual(self.collect(image(), [symbol(), other]), [])
        with self.assertRaisesRegex(ValueError, "size"):
            self.collect(image(), [dict(symbol(), size="13")])

    def test_excludes_short_and_padding(self):
        for content in [WINDOW[:-1], bytes(16), b"\xcc\x90" * 8, bytes(12) + WINDOW[:4], b"abc" * 6]:
            self.assertEqual(self.collect(image(content), [symbol(content)]), [])

    def test_only_named_code(self):
        self.assertEqual(self.collect(image(), kind="data"), [])
        for name in ["", "call_sceFoo", "agc_header_blob", "f_table_slot_descriptor_read_1", "jpt_example"]:
            self.assertEqual(self.collect(image(), name=name), [])


if __name__ == "__main__":
    unittest.main()
