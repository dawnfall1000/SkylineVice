import unittest

from capstone import Cs, CS_ARCH_X86, CS_MODE_64

if __package__:
    from .inline_slot_semantics import semantic
else:
    from inline_slot_semantics import semantic


TEXTURE = 0x0092E0D0
CONSTANT = 0x009308D0
UNKNOWN = dict(semantic_va=None, compare_site=None, publish_site=None, dirty_site=None)


def decode(code, address):
    decoder = Cs(CS_ARCH_X86, CS_MODE_64)
    decoder.detail = True
    return list(decoder.disasm(code, address))


class InlineSlotSemantics(unittest.TestCase):
    def test_texture_arm(self):
        start = 0x0369EE27
        code = bytes.fromhex(
            "0fb70da2c3d809 4885c9 743c 4189ce 41c1ee02 4a3944f340 742e "
            "4a8944f340 80e103 b801000000 4889df 4c89f6 31d2 c4e2f1f7c0 48094320 "
            "e86cf228fd 6642c78473006200000000")
        instructions = decode(code, start)
        i = next(i for i, ins in enumerate(instructions) if ins.address == 0x0369EE5F)
        self.assertEqual(semantic(instructions, i, TEXTURE),
                         dict(semantic_va=start + 7 + 0x09D8C3A2, compare_site=0x0369EE3A,
                              publish_site=0x0369EE41, dirty_site=0x0369EE5B))
        self.assertEqual(semantic(instructions, i, CONSTANT), UNKNOWN)

    def test_constant_arm_ignores_neighboring_lea(self):
        start = 0x03838E4F
        code = bytes.fromhex(
            "0fb705c489b907 44897c2460 4885c0 744d 89c3 488d0d5f89b907 c1eb02 "
            "49398cde40550000 7437 488d0d4b89b907 2403 4c89f7 4889de 31d2 "
            "49898cde40550000 b900100000 c4e2f9f7c1 49094620 e82e7a0ffd")
        instructions = decode(code, start)
        self.assertEqual(semantic(instructions, len(instructions) - 1, CONSTANT),
                         dict(semantic_va=start + 7 + 0x07B989C4, compare_site=0x03838E6C,
                              publish_site=0x03838E87, dirty_site=0x03838E99))

    def arm(self, origin="0fb70df9ffffff c1e902", between="", store="488944cb40",
            dirty="48094320", extra="", callee=TEXTURE):
        start = 0x10000
        body = bytes.fromhex(f"{origin} 483944cb40 {between} {store} {dirty} {extra}")
        code = body + b"\xe8" + (callee - start - len(body) - 5).to_bytes(4, "little")
        instructions = decode(code, start)
        return semantic(instructions, len(instructions) - 1, callee)

    def test_semantic_requires_unclobbered_word_shift(self):
        self.assertEqual(self.arm()["semantic_va"], 0x10000)
        for origin in ("0fb60df9ffffff c1e902", "0fb70df9ffffff c1e903",
                       "0fb70df9ffffff b100 c1e902", "0fb70df9ffffff c1e902 31c9",
                       "0fb70df9ffffff e800000000 c1e902", "0fb70df9ffffff c1e902" + "90" * 28):
            with self.subTest(origin=origin):
                result = self.arm(origin=origin)
                self.assertIsNone(result["semantic_va"])
                self.assertIsNotNone(result["compare_site"])

    def test_mismatched_or_ambiguous_chains(self):
        for changes in (dict(store="488944cb48"), dict(store="488944d340"),
                        dict(store="8944cb40"), dict(dirty="48094220"),
                        dict(dirty="48094328"), dict(between="31db"),
                        dict(between="b100"), dict(between="e800000000"),
                        dict(extra="483944cb40 488944cb40 48094320"),
                        dict(extra="90" * 30), dict(callee=CONSTANT)):
            with self.subTest(changes=changes):
                self.assertEqual(self.arm(**changes), UNKNOWN)


if __name__ == "__main__":
    unittest.main()
