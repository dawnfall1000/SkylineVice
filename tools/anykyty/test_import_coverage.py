import unittest

from .import_coverage import coverage, SHA


class CoverageTests(unittest.TestCase):
    def setUp(self):
        self.row = dict(status="decoded-call", library="lib", name="name", module="app.exe",
                        return_address="0x9876", site_elf="0x120", producer_elf="0x100",
                        calls="17", rdi="0xdeadbeef")

    def test_only_aggregate_addresses_and_counts_leave_capture(self):
        rows = [self.row, dict(self.row, name="second", calls="3"), dict(status="no-owner")]
        self.assertEqual(coverage(rows), {"sha256": SHA, "calls": [[288, 256, 20]]})

    def test_bad_rows_are_not_published(self):
        for rows in ([self.row, self.row], [dict(self.row, module="lib")],
                     [dict(self.row, calls="-1")], [dict(status="no-owner")]):
            with self.assertRaises(ValueError):
                coverage(rows)
