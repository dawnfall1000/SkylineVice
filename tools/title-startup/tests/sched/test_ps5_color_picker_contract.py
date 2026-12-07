"""Byte/relocation anchors for the ColorPicker CPU/dispatch split (no title execution)."""
import sys
import unittest
from pathlib import Path

from test_ps5_row180_p4_census import ELF, ROOT, elf_reader

sys.path.insert(0, str(ROOT / 'tools/ida'))
from ps5_apply_relocs import parse_relatives


@unittest.skipUnless(ELF.is_file(), 'retail ELF not mounted')
class ColorPickerContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.read = staticmethod(elf_reader(ELF.read_bytes()))

    def matches(self, anchors):
        for va, hex_bytes in anchors.items():
            with self.subTest(elf=hex(va)):
                expected = bytes.fromhex(hex_bytes)
                self.assertEqual(self.read(va + 0x10000, len(expected)), expected)

    def test_startup_shell_treats_the_stage_as_a_boolean(self):
        self.matches({
            0x02F3206E: 'e89dfeffffe878000000e883ada6ff',  # select -> shells -> semantics
            0x02F31FDF: '488b90700c0000488bb0600c0000488b80680c0000',
            0x02F32015: '48890decf9f908',  # stage 0 cell publication
            0x02F32025: '488905e4f9f908',  # stage 1 cell publication
            0x02F322A7: '4889fb4885f6740d8b3b31f6e8288ba6ff6689430c',
        })

    def test_operational_gates_dispatch_geometry_and_output_location(self):
        self.matches({
            0x01317D4F: '8a81b83400000a81a83400000f84050a0000',  # source queue counts
            0x013182D9: '8a87a839000084c00f847f04000048833d4997bb0a00',
            0x0131872F: '410fb6b2a83900004c89f7ba01000000b90100000041c6862421010001e82f8460ff',
            0x01317600: '0fb79fac49000085db0f841805000048833d29a4bb0a000f840a050000',
            0x013177AD: '83c33f',
            0x013177F1: 'c1eb06',  # (count + 63) >> 6
            0x01317AC8: '4c89f789deba01000000b90100000041c6862421010001e89c9060ff',
            0x0131888F: '488b058a91bb0a0fb735b3334a0d488b4028',  # transition of output root's view
            0x013394FE: '488b051b85b90a',  # later binding reads the same root
        })

    def test_callback_is_address_taken_and_enqueued(self):
        relatives, _ = parse_relatives(ELF)
        self.assertIn((0x0A1BAE70, 0x019168A0), relatives)
        self.matches({0x01916930: '4c8d054912a0ff'})  # work record points at 01317B80


if __name__ == '__main__':
    unittest.main()
