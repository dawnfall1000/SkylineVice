import io
import unittest

if __package__:
    from .mainview_sites import reconcile
else:
    from mainview_sites import reconcile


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

    def test_omitted_or_changed_call(self):
        for rust, code in [("", self.code), (self.rust, self.code[:-1]),
                           (self.rust, self.code[:-4] + bytes.fromhex("01000000")),
                           (self.rust.replace("Test", "Other"), self.code)]:
            with self.assertRaises(ValueError):
                list(reconcile([self.row], rust, Calls(code)))
