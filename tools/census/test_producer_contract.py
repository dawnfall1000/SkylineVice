import itertools
import tempfile
import unittest
from pathlib import Path

if __package__:
    from .producer_contract import inventory, RIPPLE, check_markers
    from .ripple_contract import _steps
else:
    from producer_contract import inventory, RIPPLE, check_markers
    from ripple_contract import _steps


class ProducerContract(unittest.TestCase):
    def test_dynamic_order_matches_stock_on_all_branches(self):
        for first, third, tail in itertools.product((False, True), repeat=3):
            active = {"body": True, "body+first": first, "body+third": third, "body+tail": tail}
            expected = [(op.split("_")[0] if n is None else n) for _, gate, op, n in RIPPLE
                        if active.get(gate) and op != "latch"]
            actual = [op if n is None else n for op, n, _ in _steps(first, third, tail)]
            self.assertEqual(expected, actual)

    def test_inventory_without_logs_or_known_consumers(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            passes = {("deferred_lighting", i): dict(effect="deferred_lighting", effect_id="42",
                      technique="Ripple", technique_id=str(i), variation="0", stages=f"0-{144+i},1-{295+i}",
                      **{"pass": str(i)}) for i in range(6)}
            catalog = {"main": ({}, passes)}
            result = inventory(root, catalog)
            self.assertEqual((result["linked"], result["unmapped"], result["sites"]), (5, 1, 10))
            with self.assertRaisesRegex(ValueError, "duplicate stock"):
                inventory(root, catalog, RIPPLE + RIPPLE[:1])
            passes["deferred_lighting", 4]["stages"] = "0-144,1-295"
            with self.assertRaisesRegex(ValueError, "stale"):
                inventory(root, catalog)

    def test_byte_count_detects_dropped_marker(self):
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp) / "err"
            log.write_bytes(b"MV-06 legacy frame: ripple first=true ripple first=false")
            with self.assertRaisesRegex(ValueError, "lost ripple"):
                check_markers([log], dict(events=1))
