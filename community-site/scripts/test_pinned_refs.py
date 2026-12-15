"""Synthetic rmap reference joins for the pinned Engine Map."""

import importlib.util
import tempfile
import unittest
from pathlib import Path


spec = importlib.util.spec_from_file_location("pinned_refs", Path(__file__).with_name("pinned-refs.py"))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class PinnedRefs(unittest.TestCase):
    def collect(self, entries, calls="", refs="", pointers="", funcs="00 08\n10 20\n30 40\n"):
        with tempfile.TemporaryDirectory() as tmp:
            dump = Path(tmp)
            for name, body in (("funcs", funcs), ("calls", calls), ("drefs", refs), ("dataptrs", pointers)):
                (dump / f"{name}.tsv").write_text(body.replace(" ", "\t"), encoding="ascii")
            return module.references([{"va": va, "kind": kind} for va, kind in entries], dump)

    def test_prefer_named_exact_sources_and_keep_zero(self):
        entries = [(0x30, "function"), (0x10, "function"), (0x80, "table"), (0x88, "vtable")]
        self.assertEqual(self.collect(entries, calls="00 30 c 1\n10 30 j 2\n00 10 c 1\n",
                                      refs="00 80 load3\n30 80 load3\n10 80 load3\n",
                                      pointers="08 80 load3\n98 88 load3\n"),
                         [[0x10, "caller", 0], [0x30, "caller", 0x10],
                          [0x80, "data-reference", 0x10], [0x88, "pointer", 0x98]])

    def test_no_neighbors_unknown_functions_or_self_references(self):
        self.assertEqual(self.collect([(0x80, "data"), (0x30, "function")],
                                      calls="30 30 c 1\n10 30 c 0\n00 31 c 1\n",
                                      refs="10 81 load3\n11 80 load3\n", pointers="80 80 load3\n"), [])

    def test_half_open_ranges_and_overlapping_functions(self):
        sites = [(va, "site") for va in (0x10, 0x12, 0x15, 0x18, 0x20, 0x28)]
        self.assertEqual(self.collect(sites, funcs="14 18\n10 20\n10 20\n"),
                         [[0x12, "container", 0x10], [0x18, "container", 0x10]])

    def test_order_independent_pointer_tie(self):
        expected = [[0x90, "pointer", 0x60]]
        for pointers in ("60 90 load3\n70 90 load3\n", "70 90 load3\n60 90 load3\n"):
            self.assertEqual(self.collect([(0x90, "data")], pointers=pointers), expected)

    def test_invalid_input(self):
        for entries in ([(True, "data")], [(1, "other")], [(1, "data"), (1, "site")]):
            with self.assertRaises(ValueError):
                self.collect(entries)


if __name__ == "__main__":
    unittest.main()
