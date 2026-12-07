"""GPU-free fixture for the r56-a2 census reconciliation.

Builds a throwaway census with four rows and runs the real tools on it:
  * one gate re-judged in a later round under a new predicate key (pkg/site kept)
    -> the later 'closed' judgement supersedes the old 'open' row;
  * one overlay-only row (r52-gates-u13.tsv) left 'open' -> non-title, not counted;
  * one proven off-menu row -> excluded from the denominator, kept in history;
  * one unresolved on-path owner refusal -> the only open gate.
Also checks that map_gate.py does not double-count a pre-classification master
(no source_class column) that still carries the overlay row as scope 'gate'.
Exit 0 = all expectations hold. No title, Cargo, GPU, window or audio.
"""

import csv
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
GATE_COLS = ('pkg root site_elf function kind owner condition stock_evidence '
             'observed_or_static fix_status note reached_on_menu').split()


def table(path, rows, cols=GATE_COLS):
    with path.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, fieldnames=cols, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        for row in rows:
            writer.writerow({c: row.get(c, '') for c in cols})


def gate(**kw):
    base = dict(root='fixture root', function='fixture producer', kind='uncovered',
                owner='fixture', stock_evidence='static', observed_or_static='static',
                note='fixture', reached_on_menu='yes')
    return {**base, **kw}


def run(*args):
    proc = subprocess.run([sys.executable, '-B', *map(str, args)], cwd=HERE,
                          capture_output=True, text=True)
    return proc.returncode, proc.stdout + proc.stderr


def rows(path):
    with path.open(encoding='utf-8', newline='') as stream:
        return list(csv.DictReader(stream, delimiter='\t'))


def main():
    failures = []

    def expect(cond, what, detail=''):
        print(('ok   ' if cond else 'FAIL ') + what)
        if not cond:
            failures.append(what)
            if detail:
                print(detail)

    with tempfile.TemporaryDirectory(prefix='r56-a2-fixture-') as tmp:
        census = Path(tmp) / 'census'
        census.mkdir()
        out = Path(tmp) / 'out'
        out.mkdir()
        old = gate(pkg='f1', site_elf='00100000', fix_status='open',
                   condition='old predicate text')
        table(census / 'r52-gates-u13.tsv', [gate(
            pkg='u13', site_elf='00300000', fix_status='open', kind='overlay',
            condition='overlay-only publication')])
        table(census / 'r53-gates-f1.tsv', [old, gate(
            pkg='f1', site_elf='00400000', fix_status='offmenu',
            condition='branch proven untaken on the menu')])
        table(census / 'r54-gates-f2.tsv', [
            {**old, 'fix_status': 'closed',
             'condition': 're-judged predicate text (pkg/site kept)'},
            gate(pkg='f2', site_elf='00200000', fix_status='open', kind='owner-refusal',
                 condition='typed refusal on the selected path')])
        empty_alias = Path(tmp) / 'aliases.tsv'
        table(empty_alias, [], ['revision', 'prior', 'revision_identity_sha256',
                                'prior_identity_sha256', 'basis'])
        empty_defer = Path(tmp) / 'deferrals.tsv'
        table(empty_defer, [], ['deferring', 'owner', 'deferring_identity_sha256',
                                'owner_identity_sha256', 'basis'])
        common = ['--census', census, '--without-witness', '--aliases', empty_alias,
                  '--deferrals', empty_defer]

        code, log = run('merge_gates.py', *common, '--through-round', 53,
                        '--master', out / 'prev.tsv', '--history', out / 'prev-history.tsv')
        expect(code == 0, 'merge through r53 (previous master)', log)
        code, log = run('merge_gates.py', *common, '--through-round', 56,
                        '--master', out / 'master.tsv', '--history', out / 'history.tsv',
                        '--supersessions', out / 'supersessions.tsv')
        expect(code == 0, 'merge through r56', log)
        master = rows(out / 'master.tsv')
        pairs = rows(out / 'supersessions.tsv')
        expect(len(pairs) == 1 and pairs[0]['revision'] == 'r54-gates-f2.tsv:2'
               and pairs[0]['state'] == 'paired', 'later re-judgement paired by pkg/site contract')
        f1 = [r for r in master if r['site_elf'] == '00100000']
        expect(len(f1) == 1 and f1[0]['fix_status'] == 'closed'
               and f1[0]['history'] == 'r53-gates-f1.tsv:2; r54-gates-f2.tsv:2',
               'superseded key collapses to one closed row with both provenance refs', str(f1))
        u13 = [r for r in master if r['pkg'] == 'u13']
        expect(len(u13) == 1 and u13[0]['source_class'] == 'overlay'
               and u13[0]['scope'] == 'non-title', 'overlay row kept for audit as non-title')

        code, log = run('map_gate.py', out / 'master.tsv')
        expect(code == 1 and '1 open' in log and 'OPEN f2 00200000' in log,
               'map_gate: exactly the refusal is open', log)
        code, log = run('r56_open_report.py', '--census', census, '--master', out / 'master.tsv',
                        '--history', out / 'history.tsv', '--previous', out / 'prev.tsv',
                        '--open', out / 'open.tsv', '--by-owner', out / 'by-owner.tsv',
                        '--skip-coverage')
        open_rows = rows(out / 'open.tsv')
        by_owner = rows(out / 'by-owner.tsv')
        expect(code == 1 and [(r['pkg'], r['site_elf']) for r in open_rows] == [('f2', '00200000')],
               'r56 report: only the refusal in the open table', log)
        expect(sum(int(r['open_gates']) for r in by_owner) == 1 and 'CHECK sum by owner 1 == '
               'unique open identities 1: ok' in log, 'r56 report: owner sum equals unique open')

        # A master written before source classification (no source_class column),
        # with the overlay row still scoped 'gate' and the refusal duplicated.
        legacy_cols = [c for c in master[0] if c != 'source_class']
        legacy = [{**r, 'scope': 'gate' if r['pkg'] == 'u13' else r['scope']} for r in master]
        legacy.append(next(r for r in master if r['pkg'] == 'f2'))
        table(out / 'legacy.tsv', legacy, legacy_cols)
        code, log = run('map_gate.py', out / 'legacy.tsv')
        expect(code == 1 and '1 open' in log and 'predates source classification' in log
               and 'duplicate menu rows' in log,
               'map_gate: legacy master not double-counted (overlay, duplicate)', log)

    print('FIXTURE', 'PASS' if not failures else f'FAIL ({len(failures)})')
    return int(bool(failures))


if __name__ == '__main__':
    raise SystemExit(main())
