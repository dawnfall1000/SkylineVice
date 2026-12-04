"""Merge menu gate ledgers and r25 witness evidence (no title execution)."""

import argparse
import csv
import json
import re
from collections import Counter, defaultdict
from pathlib import Path
from tempfile import NamedTemporaryFile


CENSUS = Path('D:/SkylineVice/target/census')
WITNESS = 'r25-witness-values-r25-witness.tsv'
DECISIONS = Path(__file__).with_name('r26_witness_decisions.json')
COLS = ('pkg root site_elf function kind owner condition stock_evidence '
        'observed_or_static fix_status note reached_on_menu source scope '
        'history prior_status source_kind witness_state witness_evidence').split()
TABLE = re.compile(r'r(2[4-9])-gates-([gcwstuv]\d+)\.tsv\Z')
HEX = re.compile(r'(?:0x)?[0-9a-f]{1,8}\Z', re.I)
PLACEHOLDER = re.compile(r'%[-+ #0-9.*hlLI]*(?:[pxXdius]|\\[rn])|unreadable=', re.I)
WITNESS_NOTE = re.compile(r'\bwitness\b', re.I)


def site(text):
    # Normalize only an actual address; keep source references and anchors distinct.
    return f'{int(text, 16):08X}' if HEX.fullmatch(text) else text


def read_rows(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        reader = csv.DictReader(stream, delimiter='\t')
        for row in reader:
            if None in row or None in row.values():
                raise ValueError(f'{path}:{reader.line_num}: malformed TSV row')
            yield reader.line_num, {key: value.strip() for key, value in row.items()}


def samples(row):
    if row['status'] not in ('observed', 'native'):
        return []
    return [chunk for chunk in row['distinct'].split(' | ')
            if chunk and not PLACEHOLDER.search(chunk)]


def witness_index(path):
    by_site = defaultdict(list)
    by_tag = defaultdict(list)
    for number, row in read_rows(path):
        row['ref'] = f'{path.name}:{number}'
        row['samples'] = samples(row)
        by_site[row['pkg'], site(row['site_elf'])].append(row)
        by_tag[row['pkg'], row['tag']].append(row)
    return by_site, by_tag


def evidence(rows):
    # Retain exact source references; include one usable sample per record for review.
    return ' | '.join(f"{w['ref']} {w['pkg']}/{w['tag']}@{site(w['site_elf'])} "
                      f"{w['status']} unreadable={w['unreadable']}"
                      + (f" [{w['samples'][0]}]" if w['samples'] else '') for w in rows)


def status(row):
    value = row['fix_status'].lower()
    if row['reached_on_menu'] == 'no' or value == 'offmenu':
        return 'offmenu'
    if value == 'closed' or (not value and row['kind'] in ('native', 'stock-safe')):
        return 'closed'
    # r26 workers give an explicit open/closed classification. Preserve it; many
    # open rows mention the old witness run in notes even when code is still needed.
    legacy_open = value == 'open' and row['source'][:3] < 'r26'
    if value == 'witness' or (legacy_open and WITNESS_NOTE.search(row['note'])):
        return 'witness'
    if value not in ('', 'open'):
        raise ValueError(f"{row['history']}: unknown gate status {value!r}")
    return 'open'


def gate_key(row):
    # Revisions can replace an exact predicate, not all callers/predicates at a PC.
    return row['root'], site(row['site_elf']), row['function'], row['condition']


def gate_tables(census):
    tables = sorted(path for path in census.glob('r2[4-9]-gates-*.tsv')
                    if TABLE.fullmatch(path.name))
    if not tables:
        raise ValueError(f'{census}: no r24..r29 gate tables')
    if any(path.name == 'r25-gates-c12.tsv' for path in tables):
        tables = [path for path in tables if path.name != 'r24-gates-g12.tsv']
    return tables


def source_rows(tables):
    for path in tables:
        for number, raw in read_rows(path):
            row = {key: raw.get(key, '') for key in COLS}
            row['source'] = path.name
            row['history'] = f'{path.name}:{number}'
            row['reached_on_menu'] = row['reached_on_menu'].lower() or 'yes'
            if row['reached_on_menu'] not in ('yes', 'no'):
                raise ValueError(f"{row['history']}: invalid reached_on_menu")
            row['scope'] = ('probe' if row['pkg'] in ('w1', 's14') else
                            'candidate' if 'stock-cut-observed' in row['observed_or_static'] else
                            'gate')
            row['source_kind'] = row['kind']
            row['fix_status'] = status(row)
            if row['source_kind'] == 'guarded->native':
                row['kind'] = 'native' if row['fix_status'] == 'closed' else 'guarded'
            yield row


def probe_matches(row, by_site, by_tag):
    package = row['root']
    tag = re.search(r'\(tag ([^ )]+)\)', row['owner'])
    if tag:
        # Native caller-return traces are keyed by return word, not probe address.
        found = by_tag[package, tag[1]]
        if tag[1] == 'state_flush_stock':
            return [w for w in found if site(w['site_elf']) == site(row['site_elf'])]
        return found
    return [w for w in by_site[package, site(row['site_elf'])]
            if w['tag'] in (row['function'], row['function'] + '_ret')]


def apply_decisions(source, by_tag, path, tolerant=False):
    for decision in json.loads(path.read_text(encoding='utf-8')):
        if tolerant:
            # Reviewed decisions bind exact samples of an older witness boot. Against a
            # newer witness they may not match; skip them (the later round's own row
            # classification then stands) instead of aborting.
            try:
                apply_decision(source, by_tag, decision)
            except ValueError as error:
                print('skipped stale decision:', str(error)[:140])
        else:
            apply_decision(source, by_tag, decision)


def apply_decision(source, by_tag, decision):
    if True:
        targets = [row for row in source if row['source'] == decision['source']
                   and site(row['site_elf']) == site(decision['site_elf'])
                   and row['function'] == decision['function']
                   and row['condition'] == decision['condition']]
        if len(targets) != 1 or decision['status'] not in ('closed', 'open'):
            raise ValueError(f'invalid or ambiguous reviewed decision: {decision}')
        row = targets[0]
        if row['fix_status'] not in ('open', 'witness'):
            raise ValueError(f"decision no longer applies to {row['history']}")
        proof = []
        for pkg, pc, tag, fragment in decision['witness']:
            matches = [w for w in by_tag[pkg, tag] if site(w['site_elf']) == site(pc)
                       and any(fragment in s for s in w['samples'])]
            if not fragment or len(matches) != 1:
                raise ValueError(f'missing or ambiguous usable witness: {pkg}/{pc}/{tag}/{fragment}')
            proof.extend(matches)
        if not proof or not decision['note'].strip():
            raise ValueError(f'decision needs a value and rationale: {decision}')
        row['witness_state'] = 'reviewed-' + decision['status']
        row['fix_status'] = decision['status']
        row['witness_evidence'] = evidence(proof)
        row['note'] += ' | r26 review: ' + decision['note']
        if 'kind' in decision:
            row['kind'] = decision['kind']


def apply_known_supersessions(batches):
    # c1 handoff explicitly relocates the g1 host source-only row to its ELF cut.
    old = [key for key, rows in batches.items() if key[1:3] == (
        'renderer_output.rs:526', 'abandon_primary -> output.retire -> PresentationProofRequired')
        and any(r['source'] == 'r24-gates-g1.tsv' for r in rows)]
    for key in old:
        replacement = (key[0], '01A1E599',
                       'Recover refused unsubmitted primary acquire (host-only subpath)', key[3])
        if any(r['source'] == 'r25-gates-c1.tsv' for r in batches.get(replacement, [])):
            # Keep the old source in the provenance, not as a second live gate.
            batches[replacement][:0] = batches.pop(key)


def reconcile(source, by_site, by_tag, decisions, tolerant=False):
    batches = defaultdict(list)
    for row in source:
        row['prior_status'] = row['fix_status']
        if row['pkg'] == 'w1':
            found = probe_matches(row, by_site, by_tag)
            usable = any(w['samples'] for w in found)
            row['witness_state'] = ('samples-captured' if usable else 'no-usable-sample')
            row['fix_status'] = 'closed' if usable else 'open'
            row['witness_evidence'] = evidence(found)
        elif row['scope'] != 'probe':
            batches[gate_key(row)].append(row)
    for path in decisions:
        apply_decisions(source, by_tag, path, tolerant)
    apply_known_supersessions(batches)

    rank = {'open': 0, 'witness': 1, 'closed': 2, 'offmenu': 3}
    result = []
    for key, versions in batches.items():
        # Across rounds the latest named classification wins. In the same round,
        # retain the most conservative classification for contradictory evidence.
        latest = max(row['source'][:3] for row in versions)
        current = [row for row in versions if row['source'].startswith(latest)]
        row = min(current, key=lambda r: (rank[r['fix_status']], gate_key(r) != key))
        pkgs = {r['pkg'] for r in versions}
        matches = [w for pkg in sorted(pkgs)
                   for w in by_site[pkg, site(row['site_elf'])]]
        if matches and not row['witness_state']:
            if any(w['samples'] for w in matches):
                row['witness_state'] = ('owner-closed' if row['fix_status'] == 'closed'
                                        else 'values-need-review')
            else:
                row['witness_state'] = 'no-usable-sample'
            row['witness_evidence'] = evidence(matches)
        row['history'] = '; '.join(item['history'] for item in versions)
        result.append(row)
    result.extend(r for r in source if r['scope'] == 'probe')
    return result


def write_master(path, rows):
    # Readers must never see a partial census during an integration refresh.
    staged = None
    try:
        with NamedTemporaryFile(mode='w', encoding='utf-8', newline='', delete=False,
                                dir=path.parent, prefix=path.name + '.', suffix='.tmp') as stream:
            staged = Path(stream.name)
            writer = csv.DictWriter(stream, fieldnames=COLS, delimiter='\t', lineterminator='\n')
            writer.writeheader()
            writer.writerows(rows)
        staged.replace(path)
    finally:
        if staged is not None:
            staged.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--census', type=Path, default=CENSUS)
    parser.add_argument('--master', type=Path)
    parser.add_argument('--witness', type=Path)
    parser.add_argument('--decisions', type=Path, action='append')
    parser.add_argument('--tolerant', action='store_true')
    args = parser.parse_args()
    master = args.master or args.census / 'r24-gates-master.tsv'
    by_site, by_tag = witness_index(args.witness or args.census / WITNESS)
    tables = gate_tables(args.census)
    source = list(source_rows(tables))
    rows = reconcile(source, by_site, by_tag, args.decisions or [DECISIONS], args.tolerant)
    write_master(master, rows)
    print(f'{len(tables)} tables / {len(source)} source rows -> {len(rows)} rows in {master}')
    print('tables:', ', '.join(p.name for p in tables))
    print('scope/status:', dict(sorted(Counter((r['scope'], r['fix_status']) for r in rows).items())))
    print('kind:', dict(sorted(Counter(r['kind'] for r in rows if r['scope'] != 'probe').items())))
    print('menu package\topen\twitness\tclosed\tcut-only open\tcut-only witness')
    per = Counter((r['pkg'], r['scope'], r['fix_status']) for r in rows)
    for pkg in sorted({r['pkg'] for r in rows if r['scope'] != 'probe'}):
        counts = [per[pkg, scope, fix] for scope, fix in
                  [('gate', 'open'), ('gate', 'witness'), ('gate', 'closed'),
                   ('candidate', 'open'), ('candidate', 'witness')]]
        print(pkg, *counts, sep='\t')


if __name__ == '__main__':
    main()
