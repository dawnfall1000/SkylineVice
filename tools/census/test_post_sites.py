import io
from pathlib import Path
import unittest

if __package__:
    from .post_sites import POST, START, disposition, pass_table, reconcile, registrations
else:
    from post_sites import POST, START, disposition, pass_table, reconcile, registrations


class Calls(io.BytesIO):
    def seek(self, offset, whence=0):
        return super().seek(offset - START - 0x4000, whence)


class PostSites(unittest.TestCase):
    def test_selected_arms(self):
        root = Path(__file__).resolve().parents[2] / POST
        passes = pass_table((root / "table.rs").read_text(encoding="utf-8"))
        owners = registrations(root)
        self.assertEqual(len(passes), 214)
        self.assertEqual(passes[16], ("PO-05", "Skip"))
        self.assertEqual(passes[94], ("PO-16", "RefuseOutput"))
        self.assertEqual({s for s, name in owners.items() if name == "rec_blur"}, {101, 212, 214})
        for state, seqs in (("omitted", [54, 117, 166, 175, 176]),
                            ("registered", [90, 101, 122, 169, 212, 214]),
                            ("refused", [94, 118, 168, 172, 177, 178, 194, 196])):
            for seq in seqs:
                with self.subTest(seq=seq):
                    self.assertEqual(disposition(seq, passes[seq][1], owners.get(seq))[0], state)
        self.assertEqual(disposition(122, "RefuseOutput", None)[0], "refused")
        status, reason = disposition(170, passes[170][1], owners[170])
        self.assertEqual(status, "refused")
        self.assertIn("config 50", reason)
        self.assertIn("EA2C7FD4", reason)

    def test_mixed_calls(self):
        code = bytes.fromhex("e8 0a000000 e8 11000000 e8 00000000")
        row = dict(seq="1", first_call_va=f"{START:X}", last_call_va=f"{START+10:X}", repeat="2")
        passes = {1: ("PO-01", "Skip")}
        result = reconcile([row], passes, {}, Calls(code))
        self.assertEqual(set(result), {(START, START + 15), (START + 10, START + 15)})
        self.assertEqual(result[START, START + 15][:3], (1, "PO-01", "omitted"))
        for change in (dict(repeat="1"), dict(last_call_va=f"{START+5:X}", repeat="1"),
                       dict(first_call_va=f"{START+1:X}"), dict(seq="2")):
            with self.assertRaises(ValueError):
                reconcile([row | change], passes, {}, Calls(code))
        with self.assertRaises(ValueError):
            reconcile([row], passes, {}, Calls(code[:-1]))

    def test_duplicate_pass(self):
        row = 'po!("PO-01", "title", [(1, 2)], [1], PoGate::Always, Skip),'
        with self.assertRaisesRegex(ValueError, "duplicate"):
            pass_table(row + "\n" + row)
