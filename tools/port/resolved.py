"""Consumer API for sv-elfmap resolved tables (crates/sv-elfmap/SCHEMA.md, `resolved/<elf_sha256>.tsv`).

    from resolved import Resolved
    r = Resolved('D:/SkylineVice/target/wk-r73-port/resolved/<sha>.tsv')
    r.va('ProcessDeferredRendererOperations')      # ELF VA, KeyError naming the entry unless status ok
    r.va_key(0x0394D3F0)                           # by legacy 1.0 key (the old hardcoded literal)
    r.pe_rva_key(0x0394D3F0)                       # + pe_bias from the header
    r.stock_key(0x0394D3F0)                        # target ELF bytes for sites
    r.require_keys([...])                          # raises once, listing every refused key
Only `ok` rows are ever returned; anything else is refused by name with its status and evidence.
"""
from pathlib import Path


class Refused(KeyError):
    pass


class Resolved:
    def __init__(self, path):
        lines = Path(path).read_text(encoding='utf-8').splitlines()
        if not lines or not lines[0].startswith('# sv-elfmap resolved v1'):
            raise ValueError(f'{path}: not an sv-elfmap resolved v1 table')
        self.header = dict(kv.split('=', 1) for kv in lines[0].split()[4:] if '=' in kv)
        self.elf_sha256 = self.header['elf_sha256']
        self.pe_bias = int(self.header.get('pe_bias', '10000'), 16)
        cols = lines[1].split('\t')
        self.rows = {}
        self.by_key = {}
        for ln in lines[2:]:
            r = dict(zip(cols, ln.split('\t')))
            self.rows[r['name']] = r
            self.by_key[int(r['key'], 16)] = r

    def _ok(self, r, what):
        if r is None:
            raise Refused(f'{what}: not in the carrier')
        if r['status'] != 'ok':
            raise Refused(f"{what} ({r['name']}): {r['status']} [{r['evidence']}]")
        return r

    def va(self, name):
        return int(self._ok(self.rows.get(name), name)['va'], 16)

    def va_key(self, key):
        return int(self._ok(self.by_key.get(key), f'{key:08X}')['va'], 16)

    def pe_rva_key(self, key):
        return self.va_key(key) + self.pe_bias

    def stock_key(self, key):
        r = self._ok(self.by_key.get(key), f'{key:08X}')
        return bytes.fromhex(r['stock']) if r['stock'] != '-' else None

    def require_keys(self, keys):
        bad = []
        for k in keys:
            try:
                self.va_key(k)
            except Refused as e:
                bad.append(str(e))
        if bad:
            raise Refused(f'{len(bad)} refused: ' + '; '.join(bad[:20]) + (' …' if len(bad) > 20 else ''))
