"""Synthetic PE fixtures for the Engine Map installed-hook receipt."""

import hashlib
import importlib.util
import json
import struct
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch


spec = importlib.util.spec_from_file_location("hook_anchors", Path(__file__).with_name("hook-anchors.py"))
anchors = importlib.util.module_from_spec(spec)
spec.loader.exec_module(anchors)

ELF_RVA = 0x11000
STUB_RVA = 0x24000
EXEC = 0x60000020


def image(*branches, stub_name=b".svtext", flags=EXEC, virtual_size=0x80):
    """Construct two PE sections and encode branches from the given ELF VAs."""
    data = bytearray(0x600)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 0x3C, 0x80)
    struct.pack_into("<4sHHIIIHH", data, 0x80, b"PE\0\0", 0x8664, 2, 0, 0, 0, 0xF0, 0x22)
    struct.pack_into("<H", data, 0x98, 0x20B)
    for index, (name, rva, size, mode) in enumerate([
        (b".elf0", ELF_RVA, 0x100, EXEC),
        (stub_name, STUB_RVA, virtual_size, flags),
    ]):
        struct.pack_into("<8sIIIIIIHHI", data, 0x188 + 40 * index,
                         name, size, rva, 0x200, 0x200 * (index + 1), 0, 0, 0, 0, mode)
    for va, opcode, target in branches:
        rva = va + 0x10000
        struct.pack_into("<Bi", data, 0x200 + rva - ELF_RVA, opcode, target - rva - 5)
    return bytes(data)


class HookAnchors(unittest.TestCase):
    def test_exact_changed_calls_and_jumps_only(self):
        unchanged = (0x1040, 0xE9, STUB_RVA)
        stock = image(unchanged, (0x1020, 0xE8, ELF_RVA))
        stage = image(unchanged, (0x1020, 0xE8, STUB_RVA), (0x1030, 0xE9, STUB_RVA + 0x7F),
                      (0x1050, 0xE9, ELF_RVA), (0x1060, 0xE8, STUB_RVA - 1))
        sites = [0x101F, 0x1020, 0x1021, 0x102F, 0x1030, 0x1031, 0x1040, 0x1050, 0x1060]
        self.assertEqual(list(anchors.installed_hooks(stock, stage, sites)), [
            {"va": 0x1020, "target": STUB_RVA, "kind": "call"},
            {"va": 0x1030, "target": STUB_RVA + 0x7F, "kind": "jump"},
        ])

    def test_absent_or_nonexecutable_stub_section(self):
        for options in ({"stub_name": b".other"}, {"flags": 0x40000040}):
            with self.subTest(options=options), self.assertRaisesRegex(ValueError, "svtext"):
                stage = image((0x1020, 0xE9, STUB_RVA), **options)
                list(anchors.installed_hooks(image(), stage, [0x1020]))

    def test_renderer_cut_address_is_the_operation_that_intercepts_the_edge(self):
        edges = [dict(caller="10", site="20", target="30", status=status)
                 for status in ("caller-entry-cut", "site-arm", "callee-entry-cut")]
        for edge, address in zip(edges, [0x10, 0x20, 0x30]):
            self.assertEqual(anchors.renderer_sites([edge]), {address})
        self.assertEqual(anchors.renderer_sites([dict(status="callee-stock-ok")]), set())

    def test_padding_and_virtual_only_bytes_excluded(self):
        for size, offset in [(0x80, 0x80), (0x300, 0x200)]:
            with self.subTest(size=size):
                stage = image((0x1020, 0xE9, STUB_RVA + offset),
                              (0x10FC, 0xE8, STUB_RVA), virtual_size=size)
                self.assertEqual(list(anchors.installed_hooks(image(), stage, [0x1020, 0x10FC])), [])

    def test_receipt_requires_both_hashes_and_excludes_canonical_data(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            stock, stage, names = root / "stock.exe", root / "stage.exe", root / "names.tsv"
            receipt, output = root / "boundary.json", root / "hooks.json"
            (root / "edges.tsv").write_text("caller\tsite\ttarget\tkind\tstatus\n", encoding="utf-8")
            stock.write_bytes(image())
            stage.write_bytes(image((0x1020, 0xE8, STUB_RVA), (0x1030, 0xE9, STUB_RVA)))
            names.write_text("va\tname\tkind\n00001020\tTable\tdata\n", encoding="utf-8")
            hashes = {"baseline_sha256": hashlib.sha256(stock.read_bytes()).hexdigest(),
                      "staged_sha256": hashlib.sha256(stage.read_bytes()).hexdigest()}
            argv = ["hook-anchors.py", str(stock), str(stage), str(root), str(output),
                    json.dumps([0x1030, 0x1020, 0x1030])]
            with patch.object(anchors, "NAMES", names), patch.object(sys, "argv", argv):
                for key in hashes:
                    with self.subTest(key=key):
                        receipt.write_text(json.dumps({**hashes, key: "0" * 64}), encoding="utf-8")
                        with self.assertRaisesRegex(ValueError, key):
                            anchors.main()
                        self.assertFalse(output.exists())
                receipt.write_text(json.dumps(hashes), encoding="utf-8")
                anchors.main()
                self.assertEqual(json.loads(output.read_text(encoding="utf-8")), {
                    **hashes, "hooks": [{"va": 0x1030, "target": STUB_RVA, "kind": "jump"}],
                })


if __name__ == "__main__":
    unittest.main()
