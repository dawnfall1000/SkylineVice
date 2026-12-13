import unittest
from unittest.mock import Mock

if __package__:
    from .binding_coverage import contracts
else:
    from binding_coverage import contracts


class BindingCoverage(unittest.TestCase):
    def setUp(self):
        self.p = dict(effect_id="842", effect="volume_atlas_utils", technique_id="1",
                      variation="0", stages="5-2882", **{"pass": "0"})
        self.r = dict(effect_id="842", stage="5-2882", status="binding", index="0",
                      kind="SampledImage", origin="USER[0]+0x28", dynamic="false",
                      first_pc="128", writable="false", detail="1", **{"pass": "0"})

    def scan(self, *rows):
        self.out = Mock()
        return contracts("main", {0: self.p}, {"5-2882": {"code_len": "448"}}, rows, self.out)

    def test_reflection_never_confers_ownership(self):
        self.assertEqual(self.scan(self.r)["descriptors"], 1)
        self.assertEqual(self.out.writerow.call_args.args[0][-1], "unknown")

    def test_refusals_are_not_empty(self):
        r = dict(self.r, **dict.fromkeys("index kind writable origin dynamic first_pc".split(), "-"))
        self.assertEqual(self.scan(dict(r, status="refused", detail="unknown view"))["incomplete_passes"], 1)
        self.assertEqual(self.scan(dict(r, status="empty", detail="-"))["empty"], 1)
        with self.assertRaises(ValueError):
            self.scan(dict(r, status="refused", detail="-"))

    def test_missing_duplicate_truncated_or_foreign(self):
        for rows in [[], [self.r, self.r], [dict(self.r, detail="2")],
                     [dict(self.r, **{"pass": "1"})], [dict(self.r, stage="5-2883")],
                     [dict(self.r, first_pc="448")], [dict(self.r, index="1")],
                     [dict(self.r, detail="2")] * 2]:
            with self.subTest(rows=rows), self.assertRaises(ValueError):
                self.scan(*rows)

    def test_no_selector_is_an_open_pass(self):
        self.p["stages"] = "-"
        self.assertEqual(self.scan()["incomplete_passes"], 1)


if __name__ == "__main__":
    unittest.main()
