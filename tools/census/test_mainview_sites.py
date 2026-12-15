import io
import unittest

if __package__:
    from .mainview_sites import START, cross_check, decode_transfers, reconcile
else:
    from mainview_sites import START, cross_check, decode_transfers, reconcile


class Calls(io.BytesIO):
    def seek(self, offset, whence=0):
        return super().seek(offset - 0x036A2590, whence)


class MainView(unittest.TestCase):
    def setUp(self):
        self.row = dict(seq="1", first_call_va="0369E590", last_call_va="0369E59A",
                        callee="Test", repeat="2", cmd_range="68")
        self.rust = ('MvRow { seq: 1, first_call_va: 0x0369E590, last_call_va: 0x0369E59A, '
                     'callee: "Test", repeat: 2, range: Some(68), pass: PassId("MV-06"), placement: Placement::MainLine,')
        self.rust = self.rust.replace("placement: MainLine", "placement: Placement::MainLine")
        self.code = bytes.fromhex("e8 0a000000 e8 11000000 e8 00000000")

    def test_intervening_call_is_separate(self):
        calls = list(reconcile([self.row], self.rust, Calls(self.code)))
        self.assertEqual([x[2] for x in calls], ["0369E590", "0369E59A"])
        self.assertEqual([x[3] for x in calls], ["0369E59F"] * 2)
        self.assertTrue(all(x[-1] == "unknown" for x in calls))

    def test_silent_omission_in_both_lists(self):
        reviewed = list(reconcile([self.row], self.rust, Calls(self.code)))
        transfers = list(decode_transfers(Calls(self.code), START + len(self.code)))
        result = list(cross_check(transfers, reviewed))
        self.assertEqual([x[3] for x in result], [1, "unlisted", 1])
        self.assertEqual(result[1], ("0369E595", "0369E5AB", "direct_call", "unlisted", "unknown"))
        with self.assertRaisesRegex(ValueError, "transfer mismatch"):
            list(cross_check([("0369E590", "0369E5AB", "direct_call")], reviewed))

    def test_instruction_interior_cannot_claim_call(self):
        # A movabs immediate begins with E8. Starting at that byte invents a call.
        code = bytes.fromhex("48 b8 e8 00000000 000000")
        fake = [(1, 1, "0369E592", "0369E597")]
        with self.assertRaisesRegex(ValueError, "outside decoded calls"):
            list(cross_check(decode_transfers(Calls(code), START + len(code)), fake))

    def test_indirect_and_outgoing_branches(self):
        code = bytes.fromhex("ff d0 ff 20 eb fa 75 00")
        result = list(decode_transfers(Calls(code), START + len(code)))
        self.assertEqual([t[2] for t in result], ["indirect_call", "indirect_jump", "external_jump"])
        self.assertEqual(result[-1][1], "0369E598")

    def test_tail_truncation_and_invalid_decode(self):
        for code in (self.code, self.code + b"\xe8"):
            with self.assertRaises(ValueError):
                list(decode_transfers(Calls(code), START + len(self.code) + 1))

    def test_rows_join_by_seq_not_position(self):
        # The native plan is in execution order (K1 re-homes seq 276-283 after 251).
        second = dict(self.row, seq="2", first_call_va="0369E595", last_call_va="0369E595", repeat="1")
        rust2 = self.rust.replace("seq: 1,", "seq: 2,").replace("0x0369E590", "0x0369E595").replace(
            "0x0369E59A", "0x0369E595").replace("repeat: 2", "repeat: 1")
        code = bytes.fromhex("e8 0a000000 e8 11000000 e8 00000000")
        calls = list(reconcile([self.row, second], rust2 + "\n" + self.rust, Calls(code)))
        self.assertEqual([(x[0], x[2]) for x in calls], [(1, "0369E590"), (1, "0369E59A"), (2, "0369E595")])
        with self.assertRaises(ValueError):
            list(reconcile([self.row, second], self.rust + "\n" + self.rust, Calls(code)))

    def test_omitted_or_changed_call(self):
        for rust, code in [("", self.code), (self.rust, self.code[:-1]),
                           (self.rust, self.code[:-4] + bytes.fromhex("01000000")),
                           (self.rust.replace("Test", "Other"), self.code)]:
            with self.assertRaises(ValueError):
                list(reconcile([self.row], rust, Calls(code)))
