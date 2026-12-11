"""GPU-free real staged-image regression for the 05309A50 observer.

Usage: py -3.12 -B -P tools/census/test_boundary_staged_probe.py baseline.exe staged.exe
Run against the batch-1 stage (before the callback's subsequent owner is installed).
"""
import csv
import importlib.util
from pathlib import Path
import sys
from collections import Counter

spec = importlib.util.spec_from_file_location('boundary_coverage', Path(__file__).with_name('boundary_coverage.py'))
assert spec is not None and spec.loader is not None
bc = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = bc
spec.loader.exec_module(bc)


def main():
    rb, rs = (bc.reader(Path(p).read_bytes()) for p in sys.argv[1:3])
    entry = 0x05309A50
    cuts = bc.load_entry_cuts(bc.ROOT / 'docs/engine/boundary-coverage/entry-cuts.tsv')
    assert cuts[entry].scope == 'observer'
    assert rb(entry + bc.SHIFT, 6) == bytes.fromhex('554889e54157')
    assert rs(entry + bc.SHIFT, 1) == b'\xe9', 'observer not staged'
    assert rs(0x05309B74 + bc.SHIFT, 7) == rb(0x05309B74 + bc.SHIFT, 7), 'not the batch-1 probe case'
    rules = bc.load_rules(bc.ROOT / 'docs/engine/boundary-coverage/covered.tsv')
    coverage = {va: bc.rule_status(rule, rb, rs) for va, rule in rules.items()}
    with (bc.ROOT / 'docs/engine/renderer-boundary/boundary_edges.tsv').open(encoding='utf-8', newline='') as f:
        edges = [e for e in csv.DictReader(f, delimiter='\t') if int(e['caller'], 16) == entry]
    assert len(edges) == 24, f'probe edge count changed: {len(edges)}'
    statuses = Counter()
    # Undo ONLY the caller-entry probe virtually. It must not change coverage of
    # any outgoing edge; independently installed site/callee cuts still count.
    def without_probe(rva, n):
        return rb(rva, n) if entry + bc.SHIFT <= rva < entry + bc.SHIFT + 6 else rs(rva, n)
    for e in edges:
        args = tuple(int(e[k], 16) for k in ('caller', 'call_site', 'callee'))
        status = bc.edge_status(*args, rb, rs, cuts, coverage, set())
        assert status == bc.edge_status(*args, rb, without_probe, cuts, coverage, set()), e
        assert status != 'caller-entry-cut', e
        statuses[status] += 1
    assert statuses['UNCOVERED'], 'probe body unexpectedly fully covered'
    print(f'PASS: {len(edges)} outgoing probe edges retained: {dict(statuses)}')


if __name__ == '__main__':
    main()
