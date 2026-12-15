import unittest

if __package__:
    from .mv_dispatch import dispatch
else:
    from mv_dispatch import dispatch


class MainViewDispatch(unittest.TestCase):
    plan = '(1, "BeginRenderPhaseJob") => T0Op::Begin,'
    begin = (1, 1, "0369E5E7", "011F6070", "BeginRenderPhaseJob", "MV-01", "MainLine")

    def test_group_registration_does_not_claim_its_rows(self):
        sites = [
            self.begin,
            (2, 1, "10", "20", "Other", "MV-05", "MainLine"),
            (3, 1, "15", "20", "Other", "MV-05", "Cold"),
            (4, 1, "1A", "20", "Other", "MV-01", "MainLine"),
        ]
        result = dispatch(sites, self.plan)
        self.assertEqual(result[0x0369E5E7, 0x011F6070][:3], (1, "MV-01", "registered"))
        self.assertEqual(result[0x10, 0x20][2], "group-only")
        self.assertEqual(result[0x15, 0x20][2], "untouched")
        self.assertEqual(result[0x1A, 0x20][2], "omitted")

    def test_moved_row_counts_both_occurrences(self):
        plan = ('(274, "Camera") => T0Op::ViewportCameraConstants,\n'
                'Moved { seq: 274, host: 217 }, Moved { seq: 274, host: 240 },')
        sites = [(274, i, pc, "AB", "Camera", "MV-16", "MainLine")
                 for i, pc in enumerate(["036BA8AD", "036BA8F1"], 1)]
        result = dispatch(sites, plan)
        self.assertEqual([row[2] for row in result.values()], ["registered"] * 2)
        with self.assertRaisesRegex(ValueError, "multiplicity"):
            dispatch(sites[:1], plan)

    def test_wrong_callee_cannot_inherit_t0(self):
        with self.assertRaisesRegex(ValueError, "unmatched"):
            dispatch([self.begin], self.plan.replace("BeginRenderPhaseJob", "Other"))
