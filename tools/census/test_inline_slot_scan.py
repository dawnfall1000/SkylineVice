import unittest

if __package__:
    from .inline_slot_scan import scan
else:
    from inline_slot_scan import scan


class InlineSlotScanTests(unittest.TestCase):
    def row(self, suffix, target=0x0092E0D0):
        edge = dict(caller="00010000", site="00010000", target=f"{target:08X}", status="UNCOVERED")
        code = b"\xe8" + (0x0092E0D0 - 0x10005).to_bytes(4, "little") + bytes.fromhex(suffix)
        return next(scan([edge], lambda va, size: code))

    def test_pending_writes_preserve_value_and_address(self):
        for value in (0, 0x120):
            row = self.row("90 6642c7847300620000" + value.to_bytes(2, "little").hex())
            self.assertEqual((row["pending_site"], row["pending_value"]), (0x10006, value))
            self.assertIsNone(row["semantic_va"])

    def test_wrong_bank_or_intervening_branch_stays_unknown(self):
        for suffix in ("6642c78473807000000000", "740b 6642c78473006200000000",
                       "e800000000 6642c78473006200000000"):
            self.assertIsNone(self.row(suffix)["pending_site"])

    def test_stale_leaf_fails(self):
        with self.assertRaisesRegex(ValueError, "target"):
            self.row("90", target=0x009308D0)
