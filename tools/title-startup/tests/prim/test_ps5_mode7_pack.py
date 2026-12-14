"""Verify the mode 7 post-pack observer's complete reachable instruction stream."""
import struct
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers.prim import attach_ps5_prim_misc as misc
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE, _vectors


class Mode7Pack(unittest.TestCase):
    def test_packer_inputs_and_stock_outcome_branches(self):
        self.assertEqual(misc._MODE7_PACK_CALL, (0x08B48B70, "e88b69e5ff"))
        self.assertEqual(misc._MODE7_PACK_ANCHORS, (
            (0x08B48B66, "4c89e7488db5f0feffff"),
            (0x08B48B75, "8a8500ffffff8885e0feffff84c0750941808c24c001000020"),
        ))

    def test_stock_call_then_void_observer_then_stock_continuation(self):
        base, iat = 0x11000000, 0x12000000
        elf, raw = misc._MODE7_PACK_CALL
        thunk = misc._Thunk(base, misc._pe(elf), raw, {"mode7_pack": iat})
        misc._mode7_pack(thunk)
        code = thunk.finish()
        cursor = 0

        def consume(expected):
            nonlocal cursor
            self.assertEqual(code[cursor:cursor + len(expected)], expected)
            cursor += len(expected)

        def relative(opcode, target):
            consume(bytes.fromhex(opcode))
            consume(struct.pack("<i", target - (base + cursor + 4)))

        self.assertIn(_vectors(0x7F), _SAVE)
        self.assertIn(_vectors(0x6F), _RESTORE)
        consume(_SAVE + _RESTORE)
        relative("e8", misc._pe(0x0899F500))
        consume(_SAVE)
        consume(bytes.fromhex("4c89e6488d95f0feffff"))
        relative("488d3d", 0)
        consume(bytes.fromhex("c5f877"))
        relative("ff15", iat)
        consume(_RESTORE)
        relative("e9", misc._pe(0x08B48B75))

    def test_map_failure_skips_invalidation_and_both_paths_restore_al(self):
        base, iat = 0x11000000, 0x12000000
        self.assertEqual(misc._MODE7_MAP_CALLS, (
            (0x06221529, "e8d2d011fb"), (0x06AAD1B8, "e8431489fa"),
        ))
        for elf, raw in misc._MODE7_MAP_CALLS:
            with self.subTest(elf=hex(elf)):
                thunk = misc._Thunk(base, misc._pe(elf), raw, {"mode7_pack": iat})
                misc._mode7_map(thunk)
                code = thunk.finish()
                expected = bytearray(_SAVE + _RESTORE)

                def relative(opcode, target):
                    expected.extend(bytes.fromhex(opcode))
                    expected.extend(struct.pack("<i", target - (base + len(expected) + 4)))

                relative("e8", misc._pe(0x0133E600))
                expected.extend(_SAVE)
                # test al,al / je past xor, xor, lea, vzeroupper and call [iat].
                expected.extend(bytes.fromhex("84c00f841400000031f631d2"))
                relative("488d3d", 0)
                expected.extend(bytes.fromhex("c5f877"))
                relative("ff15", iat)
                expected.extend(_RESTORE)
                relative("e9", misc._pe(elf + 5))
                self.assertEqual(code[:len(expected)], expected)
