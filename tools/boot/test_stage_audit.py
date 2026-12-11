"""CPU-only stage audit negative cases; synthetic bytes, no title/GPU execution."""
import importlib.util
from pathlib import Path
import unittest
import tempfile
import contextlib
import io
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('stage_audit', Path(__file__).with_name('stage_audit.py'))
assert spec is not None and spec.loader is not None
audit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(audit)


class WindowTests(unittest.TestCase):
    first = (0x10100, b'abcdef', 0x20000, b'\xe9', 'first')

    def run_audit(self, rows, chains=None, unmapped=None, missing=False, corrupt=False):
        image = bytearray(b'abcdef')
        for row in rows:
            offset = row[0] - self.first[0]
            image[offset:offset + len(row[1])] = audit.patch_bytes(row)
        if corrupt:
            image[0] ^= 1
        def read(_, site, n):
            return bytes(image[site - self.first[0]:site - self.first[0] + n])
        with patch.object(audit, 'read_rva', side_effect=read):
            return audit.audit_windows(None, rows, lambda va, n: None if missing else b'abcdef'[:n], chains, unmapped)

    def test_disjoint_window(self):
        self.assertFalse(any(self.run_audit([self.first]).values()))

    def test_unmapped_fails_unless_exact_row_allowlisted(self):
        self.assertTrue(self.run_audit([self.first], missing=True)['unmapped'])
        self.assertFalse(any(self.run_audit([self.first], missing=True,
                         unmapped={self.first: 'verified fixture mapping'}).values()))
        self.assertTrue(self.run_audit([self.first], missing=True,
                        unmapped={self.first: ''})['unmapped'])

    def test_overlap_fails_even_when_chain_bytes_match(self):
        second = (self.first[0], audit.patch_bytes(self.first), 0x21000, b'\xe9', 'second')
        rows = [self.first, second]
        failures = self.run_audit(rows)
        self.assertTrue(failures['overlaps'])
        self.assertFalse(failures['elf_bad'])
        chains = {(self.first, second): 'verified fixture chain'}
        self.assertFalse(any(self.run_audit(rows, chains=chains).values()))
        self.assertTrue(self.run_audit(rows, chains=chains, corrupt=True)['pe_bad'])
        self.assertTrue(self.run_audit(rows[::-1], chains=chains)['overlaps'])

    def test_owner_chain_requires_exact_replayed_jump(self):
        first = (0x00090520 + 0x10000, b'abcdef', 0x20000, b'\xe9', 'install_transient_constants')
        second = (first[0], audit.patch_bytes(first), 0x21000, b'\xe9', 'install_render_state_publish')
        self.assertTrue(audit.owner_chain(first, second))
        self.assertFalse(audit.owner_chain(first, second[:4] + ('install_other',)))
        self.assertFalse(audit.owner_chain(first, (first[0], b'ghijkl') + second[2:]))
        self.assertFalse(audit.owner_chain(second, first))

    def test_allowlist_does_not_hide_wrong_original(self):
        second = (self.first[0], b'ghijkl', 0x21000, b'\xe9', 'second')
        failures = self.run_audit([self.first, second], chains={(self.first, second): 'test'})
        self.assertTrue(failures['elf_bad'])

    def test_main_exits_nonzero_for_overlap_or_unmapped(self):
        second = (self.first[0], audit.patch_bytes(self.first), 0x21000, b'\xe9', 'second')
        for rows, elf in (([self.first], lambda va, n: None),
                          ([self.first, second], lambda va, n: b'abcdef'[:n])):
            with tempfile.TemporaryDirectory() as tmp:
                final = audit.patch_bytes(rows[-1])
                with patch.object(audit.sys, 'argv', ['audit', 'unused.exe', 'negative', '--out', tmp]), \
                     patch.object(audit, 'trace', return_value=(None, rows)), \
                     patch.object(audit, 'elf_reader', return_value=elf), \
                     patch.object(audit, 'read_rva', return_value=final), \
                     contextlib.redirect_stdout(io.StringIO()), self.assertRaises(SystemExit) as exc:
                    audit.main()
                self.assertEqual(exc.exception.code, 1)

    def test_checked_prologue_order(self):
        deps = [('reader', 'writer')]
        audit.check_install_order(['reader', 'writer'], deps)
        for calls in (['writer', 'reader'], ['writer'], ['reader'], ['reader', 'writer', 'reader']):
            with self.assertRaises(AssertionError):
                audit.check_install_order(calls, deps)


if __name__ == '__main__':
    unittest.main()
