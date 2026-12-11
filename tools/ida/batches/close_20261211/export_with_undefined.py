"""Run the stock text exporter and include close_20261211 comments on undefined IDA items.

IDA next_head() only returns defined heads, but IDA can retain comments on
undefined data addresses. The canonical verify results explicitly supply the
relevant heads for this batch; read their comments directly from the private IDB.
"""
from pathlib import Path
import json
import idc

base = Path(__file__).resolve().parents[2] / 'export-db/export_db.py'
verify = Path(idc.ARGV[2])
heads = {r['head'] for r in json.loads(verify.read_text(encoding='utf-8'))}
prior = Path(__file__).resolve().parents[4] / 'target/wk-ida-r340/apply-result.json'
assert prior.is_file(), 'prior undefined-item annotation heads are required'
heads.update(r['head'] for r in json.loads(prior.read_text(encoding='utf-8')))
heads.update(r['head'] for r in json.loads((prior.parents[1]/'metadata-reconciliation-t_772cce38/apply-result.json').read_text(encoding='utf-8')))
script = base.read_text(encoding='utf-8')
point = "with open(os.path.join(out, 'prototypes.tsv'), 'w', encoding='utf-8', newline='\\n') as f:"
assert script.count(point) == 1
block = '''    # Undefined items do not occur in next_head(); place their comments in the same TSV.
    for ea in sorted(heads):
        if ida_bytes.is_head(ida_bytes.get_full_flags(ea)):
            continue
        for rpt, kind in ((0, 'line'), (1, 'line_rpt')):
            c = ida_bytes.get_cmt(ea, rpt)
            if c:
                f.write('%08X\\t%s\\t%s\\n' % (ea, kind, esc(c)))
'''
exec(compile(script.replace(point, block+point), str(base), 'exec'))