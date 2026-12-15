import unittest

if __package__:
    from .dispatcher_sites import classify, apply_reviews
else:
    from dispatcher_sites import classify, apply_reviews


class DispatcherTests(unittest.TestCase):
    plans = {1: {(2, 3): (94, "PO-16", "refused", "LUT")}}
    edge = ("01", "02", "03", "call", "UNCOVERED")

    def test_reviews_require_original_triple_and_do_not_override_named_routes(self):
        rows = list(classify([self.edge], {1: {}}))
        review = {self.edge[:3]: ("partial", "scope")}
        self.assertEqual(list(apply_reviews(rows, review, [self.edge]))[0][6], "partial")
        named = list(classify([self.edge], self.plans))
        self.assertEqual(list(apply_reviews(named, review, [self.edge])), named)
        for reviews, edges in [({}, [self.edge]), (review, [])]:
            with self.assertRaises(ValueError):
                list(apply_reviews(rows, reviews, edges))

    def test_exact_join_and_exclusions(self):
        rows = list(classify([self.edge, ("01", "04", "03", "call", "UNCOVERED"),
                              (*self.edge[:4], "site-arm"), ("05", *self.edge[1:])], self.plans))
        self.assertEqual([row[6] for row in rows], ["refused", "unlisted"])

    def test_mismatch_and_duplicate(self):
        for other in [self.edge, ("01", "02", "04", "call", "UNCOVERED")]:
            with self.assertRaises(ValueError):
                list(classify([self.edge, other], self.plans))
