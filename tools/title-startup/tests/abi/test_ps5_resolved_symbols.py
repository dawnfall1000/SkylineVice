"""CPU-only checks of the sv-elfmap consumer boundary."""

import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
from installers import symbols


class ResolvedTables(unittest.TestCase):
    def test_scanner_schema_alias_moves_rva_and_sidecar_keeps_elf_va(self):
        sha = 'a' * 64
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / f'{sha}.tsv'
            path.write_text(
                f'# sv-elfmap resolved v1 elf_sha256={sha} carrier_sha256={sha} pe_bias=10000 status=1/2\n'
                'name\tkind\tkey\tva\tsize\tstock\tstatus\tmethod\tconfidence\tevidence\n'
                'IDA_alias\tdata\t0E3BECD0\t0C008800\t8\t-\tok\txref\t1.00\tfixture\n'
                'NotBound\tsite\t0000ABCD\t-\t8\t-\tmissing\texact\t0.00\tfixture\n',
                encoding='ascii',
            )
            self.assertEqual(symbols.for_elf(sha, directory=work), path)
            with self.assertRaisesRegex(ValueError, 'does not identify eboot SHA-256'):
                symbols.for_elf('b' * 64, path)
            result = symbols.load(path)
            self.assertEqual(result['SamplerDescriptorCpuTable'], 0x0C008800)
            self.assertNotIn('NotBound', result)
            old = symbols._path, symbols._table
            try:
                symbols._path, symbols._table = path, result
                self.assertEqual(symbols.pe_sym('SamplerDescriptorCpuTable'), 0x0C018800)
                with self.assertRaisesRegex(ValueError, 'unresolved ELF symbol NotBound'):
                    symbols.sym('NotBound')
            finally:
                symbols._path, symbols._table = old
            out = Path(work) / 'fixture.svsym'
            symbols.write_runtime(out, result)
            self.assertIn(b'SamplerDescriptorCpuTable\t0c008800\n', out.read_bytes())

    def test_json_duplicate_key_and_unsupported_bias(self):
        with tempfile.TemporaryDirectory() as work:
            path = Path(work) / 'table.json'
            row = dict(name='SomeFunction+22', key='00010000', va='0x10200', status='ok')
            for bias, entries, message in [
                ('0x20000', [row], 'unsupported PE bias'),
                ('0x10000', [row, dict(row, name='DuplicateKey')], 'repeated carrier key'),
            ]:
                path.write_text(json.dumps(dict(schema='sv-elfmap/resolved/v1', pe_bias=bias, entries=entries)),
                                encoding='ascii')
                with self.subTest(message=message), self.assertRaisesRegex(ValueError, message):
                    symbols.load(path)


if __name__ == '__main__':
    unittest.main()
