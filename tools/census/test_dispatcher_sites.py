import unittest

if __package__:
    from .dispatcher_sites import classify
else:
    from dispatcher_sites import classify


class DispatcherTests(unittest.TestCase):
    plans = {1: {(2, 3): (94, "PO-16", "refused", "LUT")}}
    edge = ("01", "02", "03", "call", "UNCOVERED")

    def test_exact_join_and_exclusions(self):
        rows = list(classify([self.edge, ("01", "04", "03", "call", "UNCOVERED"),
                              (*self.edge[:4], "site-arm"), ("05", *self.edge[1:])], self.plans))
        self.assertEqual([row[6] for row in rows], ["refused", "unlisted"])

    def test_mismatch_and_duplicate(self):
        for other in [self.edge, ("01", "02", "04", "call", "UNCOVERED")]:
            with self.assertRaises(ValueError):
                list(classify([self.edge, other], self.plans))
