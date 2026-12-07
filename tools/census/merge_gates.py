"""Merge menu gate ledgers and r25 witness evidence (no title execution)."""

import argparse
import csv
import hashlib
import json
import re
import sys
from collections import Counter, defaultdict
from pathlib import Path
from tempfile import NamedTemporaryFile


CENSUS = Path('D:/SkylineVice/target/census')
WITNESS = 'r25-witness-values-r25-witness.tsv'
DECISIONS = Path(__file__).with_name('r26_witness_decisions.json')
COLS = ('pkg root site_elf function kind owner condition stock_evidence '
        'observed_or_static fix_status note reached_on_menu source scope '
        'history prior_status source_kind witness_state witness_evidence source_status '
        'source_class').split()
ALIASES = Path(__file__).with_name('r53_gate_aliases.tsv')
DEFERRALS = Path(__file__).with_name('r56_owner_deferrals.tsv')
TABLE = re.compile(r'r(\d+)-gates-(.+)\.tsv\Z')
GENERATED_PACKAGES = {'master', 'package-report'}
OPTIONAL_TAIL = {'note', 'reached_on_menu'}
REQUIRED_GATE_COLS = {'pkg', 'root', 'site_elf', 'function', 'kind', 'condition', 'fix_status'}
# These ledgers measure sv-shader lowering, not title gate reachability. Retain
# their records in the master for audit, without letting them vote on a gate.
SHADER_PACKAGES = {
    31: {'x1', 'x5'}, 34: {'a1', 'a2', 'a3', 'a4'},
    35: {'b1', 'b2', 'b3', 'b4', 'b5'}, 38: {'e1', 'e2', 'e3', 'e4'},
    42: {'h2', 'h3', 'h4'}, 44: {'k1', 'k3'}, 47: {'n1', 'n2', 'n4'},
    49: {'p1', 'p2', 'p3', 'p5'}, 50: {'q1'}, 51: {'t2', 't3', 't4', 't5'},
    52: {'v1', 'v2', 'v3', 'v4', 'v5', 'v6', 'v7'},
}
ACTIVE_SCOPES = {'gate', 'candidate'}
AUDIT_SCOPES = {'forecast', 'probe', 'shader-audit', 'non-title', 'rollup', 'superseded'}
# r53-w1 is the witness-profile manifest: it copies earlier rows as probes and
# must not re-vote them (its rows are all 'witness' by construction).
PROBE_TABLES = {'r25-gates-w1.tsv', 'r26-gates-s14.tsv', 'r53-gates-w1.tsv'}
FORECAST_TABLES = {'r29-gates-v7.tsv'}
# Reachability values. 'unknown' (r53-z1, r54-p3 reader censuses) is not a proof
# of off-menu, so it stays in the menu denominator.
REACHED = {'yes', 'no', 'unknown'}
# From this round the package method requires a re-judged row to keep the input
# row's pkg and site_elf (r53-packages.md "Method"), so a rewritten predicate
# under the same (pkg, root, site, function) supersedes by contract.
CONTRACT_FROM_ROUND = 53
HEX = re.compile(r'(?:0x)?[0-9a-f]{1,8}\Z', re.I)
PLACEHOLDER = re.compile(r'%[-+ #0-9.*hlLI]*(?:[pxXdius]|\\[rn])|unreadable=', re.I)
WITNESS_NOTE = re.compile(r'\bwitness\b', re.I)


def classify_source(name, round_no, pkg, row):
    # Classify by emitting table and, for mixed tables, by the demonstrated
    # subject of the row. A shader report can carry an ELF selection anchor.
    if pkg in SHADER_PACKAGES.get(round_no, set()):
        return 'shader-coverage', 'shader-audit'
    if name == 'r52-gates-u13.tsv':
        return 'overlay', 'non-title'
    if row['kind'] == 'shader-lowering coverage':
        # r53-x2 / r54-p12 sv-shader lowering ledgers (title-independent counts).
        return 'shader-coverage', 'shader-audit'
    if row['kind'] == 'hand-lowerer-route' and name != 'r51-gates-s9.tsv':
        # r54-p5 re-judges the r51-s9 hand-lowerer migration rows: same class.
        return 'host-shader-migration', 'non-title'
    if name == 'r50-gates-r3.tsv' and row['kind'] == 'rax-review':
        return 'rax-review', 'non-title'
    if name == 'r43-gates-j2.tsv' and row['owner'].startswith('sv-shader'):
        return 'shader-coverage', 'shader-audit'
    if (name in {'r37-gates-d5.tsv', 'r40-gates-g4.tsv'} and row['pkg'] == 'x3'
            and row['site_elf'] == 'n/a'):
        return 'shader-coverage', 'shader-audit'
    if (name == 'r51-gates-s9.tsv' and (row['kind'] == 'hand-lowerer-route'
            or row['function'].startswith('sv_frame::startup_regular_blit'))):
        # A working hand-lowered route does not need the generic shader ABI to boot.
        return 'host-shader-migration', 'non-title'
    if name == 'r52-gates-u10.tsv' and row['site_elf'] == '062FCF77/062FD152':
        return 'shader-coverage', 'shader-audit'
    if ((name == 'r31-gates-x3.tsv' and row['site_elf'].startswith('n/a'))
            or (name == 'r52-gates-u1.tsv' and row['root'].startswith('shader x3')
                and row['site_elf'] == 'n/a')):
        return 'shader-coverage', 'shader-audit'
    if name == 'r52-gates-u7.tsv' and (row['kind'] in {'row-summary', 'direct-console-sink'}
                                       or row['note'].startswith('master open row (')):
        # The u7 handoff states that every such sink is already in the master;
        # keep the startup reachability edges but do not count them as new cuts.
        return 'startup-walk-rollup', 'rollup'
    if row['source_class'] == 'non-title':
        return 'non-title', 'non-title'
    if row['source_class'] not in {'', 'title'}:
        raise ValueError(f"{row['history']}: invalid declared source_class {row['source_class']!r}")
    return 'title', 'gate'


def site(text):
    # Normalize only an actual address; keep source references and anchors distinct.
    return f'{int(text, 16):08X}' if HEX.fullmatch(text) else text


def read_rows(path, optional_tail=()):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        reader = csv.DictReader(stream, delimiter='\t', strict=True)
        fields = reader.fieldnames or []
        if len(set(fields)) != len(fields) or '' in fields:
            raise ValueError(f'{path}: duplicate or empty TSV column name')
        for row in reader:
            missing = {key for key, value in row.items() if value is None}
            if None in row or not missing.issubset(optional_tail):
                raise ValueError(f'{path}:{reader.line_num}: malformed TSV row')
            yield reader.line_num, {key: (value or '').strip() for key, value in row.items()}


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
    if value == 'fixed':
        value = 'closed'
    elif value in ('left', 'guarded', 'uncovered', 'owner-refusal'):
        value = 'open'
    if value == 'closed' or (not value and row['kind'] in ('native', 'stock-safe')):
        return 'closed'
    # r26 workers give an explicit open/closed classification. Preserve it; many
    # open rows mention the old witness run in notes even when code is still needed.
    legacy_open = value == 'open' and source_round(row['source']) < 26
    if value == 'witness' or (legacy_open and WITNESS_NOTE.search(row['note'])):
        return 'witness'
    if value not in ('', 'open'):
        # Unknown worker vocabulary is never treated as closed.
        print(f"warning: {row['history']}: unknown gate status {value!r} counted as open", file=sys.stderr)
    return 'open'


def gate_key(row):
    # Revisions can replace an exact predicate, not all callers/predicates at a PC.
    return row['root'], site(row['site_elf']), row['function'], row['condition']


def identity_fingerprint(row):
    payload = json.dumps(gate_key(row), ensure_ascii=False, separators=(',', ':'))
    return hashlib.sha256(payload.encode('utf-8')).hexdigest()


def reviewed_identities(source, path, tolerant=False):
    """Resolve documented predicate rewrites; never match by site or pkg alone."""
    if path is None:
        return {}
    refs = {r['history']: r for r in source}
    tables = {r['source'] for r in source}
    aliases = {}
    for number, item in read_rows(path):
        revision, prior = item['revision'], item['prior']
        if revision.rsplit(':', 1)[0] not in tables:
            continue  # --through-round predates this input, or it is not present
        try:
            if not item['basis']:
                raise ValueError('missing evidentiary basis')
            target = []
            for field, ref in [('revision', revision), ('prior', prior)]:
                row = refs.get(ref)
                if (row is None or row['scope'] not in ACTIVE_SCOPES
                        or identity_fingerprint(row) != item[field + '_identity_sha256']):
                    raise ValueError(f'{ref} missing, non-title, or changed identity')
                target.append(gate_key(row))
            new, old = target
            if new in aliases and aliases[new] != old:
                raise ValueError(f'conflicting prior identity for {revision}')
            if new != old:
                aliases[new] = old
        except ValueError as exc:
            msg = f'{path.name}:{number}: {exc}'
            if not tolerant:
                raise ValueError(msg) from exc
            print(f'warning: ignored reviewed identity: {msg}', file=sys.stderr)
    resolved = {}
    for new in aliases:
        old = new
        seen = set()
        while old in aliases:
            if old in seen:
                raise ValueError(f'{path.name}: cyclic reviewed identity at {old}')
            seen.add(old)
            old = aliases[old]
        resolved[new] = old
    return resolved


def reviewed_deferrals(source, path, tolerant=False):
    """Same-round rows that explicitly defer a gate to its owner package's row.

    Returns {deferring history ref: owner history ref}. Both rows are pinned by
    identity fingerprint and must come from the same round; the deferring row
    still stays in history, it just does not vote against its named owner.
    """
    if path is None or not path.is_file():
        return {}
    refs = {r['history']: r for r in source}
    result = {}
    for number, item in read_rows(path):
        deferring, owner = item['deferring'], item['owner']
        if deferring.rsplit(':', 1)[0] not in {r['source'] for r in source}:
            continue
        try:
            if not item['basis']:
                raise ValueError('missing basis')
            rows = []
            for field, ref in [('deferring', deferring), ('owner', owner)]:
                row = refs.get(ref)
                if row is None or identity_fingerprint(row) != item[field + '_identity_sha256']:
                    raise ValueError(f'{ref} missing or changed identity')
                rows.append(row)
            if source_round(rows[0]['source']) != source_round(rows[1]['source']):
                raise ValueError('deferral must stay within one round')
            result[deferring] = owner
        except ValueError as exc:
            msg = f'{path.name}:{number}: {exc}'
            if not tolerant:
                raise ValueError(msg) from exc
            print(f'warning: ignored owner deferral: {msg}', file=sys.stderr)
    return result


def source_id(name):
    match = TABLE.fullmatch(name)
    if match is None:
        raise ValueError(f'not a round gate table: {name}')
    return int(match[1]), match[2]


def source_round(name):
    return source_id(name)[0]


def gate_tables(census, through_round=50, master=None):
    tables = []
    for path in census.glob('r*-gates-*.tsv'):
        match = TABLE.fullmatch(path.name)
        if (match and 20 <= int(match[1]) <= through_round
                and match[2] not in GENERATED_PACKAGES and path.resolve() != master):
            tables.append(path)
    tables.sort(key=lambda path: (source_round(path.name), path.name))
    if not tables:
        raise ValueError(f'{census}: no r20..r{through_round} gate tables')
    return tables


def source_rows(tables):
    has_c12 = any(path.name == 'r25-gates-c12.tsv' and any(read_rows(path, OPTIONAL_TAIL))
                  for path in tables)
    for path in tables:
        round_no, pkg = source_id(path.name)
        found = False
        for number, raw in read_rows(path, OPTIONAL_TAIL):
            found = True
            if missing := REQUIRED_GATE_COLS - raw.keys():
                raise ValueError(f'{path}:{number}: missing gate columns {sorted(missing)}')
            row = {key: raw.get(key, '') for key in COLS}
            row['pkg'] = row['pkg'] or pkg
            row['source'] = path.name
            row['history'] = f'{path.name}:{number}'
            row['reached_on_menu'] = row['reached_on_menu'].lower() or 'yes'
            if row['reached_on_menu'] not in REACHED:
                raise ValueError(f"{row['history']}: invalid reached_on_menu")
            # The r29 bundled key/interner row claimed the reader was served;
            # r29 first-stop proves the reader traps *before* interning. Keep the
            # old prediction as audit, not a closed gate next to r30-w1's split.
            historical_blit_bundle = (path.name == 'r29-gates-v1.tsv'
                                      and row['site_elf'] == '0642EE76/0642EEF9')
            row['source_class'], classified_scope = classify_source(path.name, round_no, pkg, row)
            row['scope'] = (classified_scope if classified_scope != 'gate' else
                            'superseded' if has_c12 and path.name == 'r24-gates-g12.tsv' else
                            'probe' if path.name in PROBE_TABLES else
                            'forecast' if path.name in FORECAST_TABLES or historical_blit_bundle else
                            'candidate' if 'stock-cut-observed' in row['observed_or_static'] else
                            'gate')
            row['source_kind'] = row['kind']
            row['source_status'] = row['fix_status']
            own_rejudgement(path.name, round_no, pkg, raw, row)
            row['fix_status'] = status(row)
            if row['source_kind'] == 'guarded->native':
                row['kind'] = 'native' if row['fix_status'] == 'closed' else 'guarded'
            yield row
        if not found:
            print(f'warning: {path.name}: no gate rows', file=sys.stderr)


def own_rejudgement(name, round_no, pkg, raw, row):
    """Honour a table's own re-judgement column (r54-q1 wrote r54_q1_fix_status).

    The column must belong to the emitting table, use the master vocabulary and
    carry a basis; the raw fix_status stays in source_status for provenance.
    """
    prefix = f'r{round_no}_{pkg}_'
    value = raw.get(prefix + 'fix_status', '').lower()
    if not value:
        return
    basis = raw.get(prefix + 'basis', '')
    if value not in ('closed', 'open', 'witness', 'offmenu') or not basis:
        raise ValueError(f"{row['history']}: {prefix}fix_status needs master vocabulary and a basis")
    decision = raw.get(prefix + 'decision', '')
    row['fix_status'] = value
    row['note'] = ' | '.join(filter(None, (
        row['note'], f'{prefix[:-1]} re-judgement {value} ({decision}): {basis}')))


def contract_supersessions(source, aliases):
    """Pair round>=CONTRACT_FROM_ROUND re-judgements whose predicate text changed.

    A revision row qualifies when its pkg names an earlier package (not the
    emitting one), its site is an address, and within (pkg, root, site,
    function) exactly one earlier identity is not matched exactly by this table
    and exactly one identity of this table is new. Everything else stays
    separate and is reported as unpaired. Returns (aliases, pairs, unpaired).
    """
    aliases = dict(aliases)
    groups = defaultdict(list)  # (pkg, root, site, function) -> canonical keys
    known = set()
    pairs, unpaired = [], []
    by_table = defaultdict(list)
    for row in source:
        if row['scope'] in ACTIVE_SCOPES:
            by_table[row['source']].append(row)

    def group(row):
        return row['pkg'], row['root'], site(row['site_elf']), row['function']

    for name in sorted(by_table, key=lambda n: (source_round(n), n)):
        round_no, emitter = source_id(name)
        rows = by_table[name]
        if round_no >= CONTRACT_FROM_ROUND:
            exact = defaultdict(set)
            fresh = defaultdict(list)
            for row in rows:
                key = gate_key(row)
                if key in known or key in aliases:
                    exact[group(row)].add(aliases.get(key, key))
                elif (row['pkg'] != emitter and HEX.fullmatch(row['site_elf'])):
                    fresh[group(row)].append(row)
            for grp, revs in fresh.items():
                prior = [k for k in dict.fromkeys(groups.get(grp, ())) if k not in exact[grp]]
                distinct = list(dict.fromkeys(gate_key(r) for r in revs))
                if len(prior) == 1 and len(distinct) == 1:
                    aliases[distinct[0]] = prior[0]
                    pairs.append((revs[0]['history'], prior[0]))
                elif prior or any(g[:1] + g[2:3] == grp[:1] + grp[2:3] for g in groups):
                    unpaired.extend((r['history'], len(prior)) for r in revs)
        for row in rows:
            key = gate_key(row)
            canon = aliases.get(key, key)
            known.add(key)
            if canon not in groups[group(row)]:
                groups[group(row)].append(canon)
    return aliases, pairs, unpaired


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
    review_count = 0
    for decision in json.loads(path.read_text(encoding='utf-8')):
        try:
            apply_decision(source, by_tag, decision)
            review_count += 1
        except ValueError as error:
            if not tolerant:
                raise
            print('skipped stale decision:', str(error)[:140])
    print(f'{path.name}: {review_count} decisions applied')


def apply_decision(source, by_tag, decision):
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
    row['note'] += ' | reviewed decision: ' + decision['note']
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


def reconcile(source, by_site, by_tag, decisions, historical_decisions=(), tolerant=False,
              aliases=None, deferrals=None):
    aliases = aliases or {}
    deferrals = deferrals or {}
    batches = defaultdict(list)
    site_values = defaultdict(list)
    for (pkg, pc), values in by_site.items():
        if HEX.fullmatch(pc):
            site_values[pc].extend(values)
    for row in source:
        row['prior_status'] = row['fix_status']
        if row['source'] == 'r25-gates-w1.tsv':
            found = probe_matches(row, by_site, by_tag)
            usable = any(w['samples'] for w in found)
            row['witness_state'] = ('samples-captured' if usable else 'no-usable-sample')
            row['fix_status'] = 'closed' if usable else 'open'
            row['witness_evidence'] = evidence(found)
        elif row['scope'] in ACTIVE_SCOPES:
            key = gate_key(row)
            batches[aliases.get(key, key)].append(row)
    for path, witness in historical_decisions:
        _, historical_by_tag = witness_index(witness)
        apply_decisions(source, historical_by_tag, path, tolerant)
    for path in decisions:
        apply_decisions(source, by_tag, path, tolerant)
    apply_known_supersessions(batches)

    rank = {'open': 0, 'witness': 1, 'closed': 2, 'offmenu': 3}
    result = []
    for key, versions in batches.items():
        # Across rounds the latest named classification wins. In the same round,
        # retain the most conservative classification for contradictory evidence.
        latest = max(source_round(row['source']) for row in versions)
        current = [row for row in versions if source_round(row['source']) == latest]
        present = {r['history'] for r in current}
        current = [r for r in current if deferrals.get(r['history']) not in present]
        row = min(current, key=lambda r: (rank[r['fix_status']], gate_key(r) != key))
        pkgs = {r['pkg'] for r in versions}
        pc = site(row['site_elf'])
        matches = [w for pkg in sorted(pkgs) for w in by_site[pkg, pc]]
        if matches and not row['witness_state']:
            row['witness_state'] = ('values-need-review' if any(w['samples'] for w in matches)
                                    else 'no-usable-sample')
            row['witness_evidence'] = evidence(matches)
        # A PC can recur in unrelated callers, so cross-package matches are leads,
        # not proof of the gate predicate. In particular, silence never closes it.
        leads = [w for w in site_values.get(pc, ()) if w['pkg'] not in pkgs and w['samples']]
        if leads:
            lead_evidence = 'site-only (not disposition proof): ' + evidence(leads)
            row['witness_evidence'] = ' | '.join(filter(None, (row['witness_evidence'], lead_evidence)))
            if not row['witness_state']:
                row['witness_state'] = 'site-only-review'
        previous_proofs = [f"{r['witness_state']} in {r['history']}: {r['witness_evidence']}"
                           for r in versions if r is not row and r['witness_state'].startswith('reviewed-')]
        if previous_proofs:
            row['witness_evidence'] = ' | '.join(filter(None, (row['witness_evidence'],
                'superseded review (not current disposition): ' + ' | '.join(previous_proofs))))
        row['history'] = '; '.join(item['history'] for item in versions)
        result.append(row)
    result.extend(r for r in source if r['scope'] not in ACTIVE_SCOPES)
    return result


def verify_history(source_refs, rows):
    published = Counter(ref for row in rows for ref in row['history'].split('; '))
    expected = Counter(source_refs)
    if published != expected:
        missing, extra = expected - published, published - expected
        raise ValueError(f'gate provenance mismatch: missing {list(missing)[:10]}, '
                         f'extra {list(extra)[:10]}')


def write_table(path, columns, rows):
    # Readers must never see a partial census during an integration refresh.
    staged = None
    try:
        with NamedTemporaryFile(mode='w', encoding='utf-8', newline='', delete=False,
                                dir=path.parent, prefix=path.name + '.', suffix='.tmp') as stream:
            staged = Path(stream.name)
            writer = csv.DictWriter(stream, fieldnames=columns, delimiter='\t', lineterminator='\n')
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
    parser.add_argument('--include-shard', type=Path, action='append', default=[],
                        help='include only these named extra worker shards beyond the round cutoff')
    parser.add_argument('--through-round', type=int, default=50,
                        help='merge r20 through this round inclusive (default: 50)')
    witness_mode = parser.add_mutually_exclusive_group()
    witness_mode.add_argument('--witness', type=Path)
    witness_mode.add_argument('--without-witness', action='store_true',
                              help='recover a partial census without replaying missing witness evidence')
    decision_mode = parser.add_mutually_exclusive_group()
    decision_mode.add_argument('--decisions', type=Path, action='append')
    decision_mode.add_argument('--no-decisions', action='store_true',
                               help='index witnesses for review without replaying default decisions')
    parser.add_argument('--historical-decisions', type=Path, action='append', nargs=2,
                        metavar=('DECISIONS', 'WITNESS'), default=[],
                        help='bind reviewed decisions to their original capture, not --witness')
    parser.add_argument('--require-r30', action='store_true',
                        help='fail before publishing unless all six r30 package tables exist')
    parser.add_argument('--tolerant', action='store_true')
    parser.add_argument('--aliases', type=Path, default=ALIASES,
                        help='reviewed predicate identity rewrites (default: tracked r53 table)')
    parser.add_argument('--history', type=Path,
                        help='also publish every pre-merge source row with its original disposition')
    parser.add_argument('--deferrals', type=Path, default=DEFERRALS,
                        help='reviewed same-round owner deferrals (default: tracked r56 table)')
    parser.add_argument('--supersessions', type=Path,
                        help='write the contract (pkg/site kept) supersession pairs and unpaired rows')
    args = parser.parse_args()
    master = args.master or args.census / 'r24-gates-master.tsv'
    tables = gate_tables(args.census, args.through_round, master.resolve())
    seen_names = {p.name for p in tables}
    for path in args.include_shard:
        match = TABLE.fullmatch(path.name)
        if (match is None or int(match[1]) <= args.through_round or match[2] in GENERATED_PACKAGES
                or not path.is_file() or path.name in seen_names or path.resolve() == master.resolve()):
            parser.error(f'invalid extra worker shard: {path}')
        tables.append(path)
        seen_names.add(path.name)
    tables.sort(key=lambda path: (source_round(path.name), path.name))
    missing = {f'r30-gates-w{i}.tsv' for i in range(1, 7)} - {p.name for p in tables}
    if args.require_r30 and missing:
        parser.error('missing r30 inputs: ' + ', '.join(sorted(missing)))
    if missing and (master.name.startswith('r30-') or len(missing) < 6):
        print('r30 snapshot: missing ' + ', '.join(sorted(missing)))
    if args.without_witness:
        if args.decisions or args.historical_decisions:
            parser.error('--without-witness cannot apply reviewed decisions')
        print('PARTIAL RECOVERY: no witness index or reviewed decisions applied')
        by_site, by_tag = defaultdict(list), defaultdict(list)
    else:
        by_site, by_tag = witness_index(args.witness or args.census / WITNESS)
    source = list(source_rows(tables))
    loaded = {row['source'] for row in source}
    # The per-site s2 and u7/u8/u9 ledgers replace these c1 inventory rows,
    # not the underlying conditional terrain or callback work.
    for row in source:
        name, fn = row['source'], row['function']
        inherited_summary = name in {'r36-gates-c1.tsv', 'r52-gates-u1.tsv'}
        if inherited_summary and (
            (fn in {'terrain compute dispatches / copy', 'terrain compute dispatches/copy'}
             and 'r51-gates-s2.tsv' in loaded)
            or (fn == 'row 181 callees after 02F34B00'
                and {'r52-gates-u7.tsv', 'r52-gates-u8.tsv', 'r52-gates-u9.tsv'} <= loaded)
        ):
            row['source_class'], row['scope'] = 'startup-walk-rollup', 'rollup'
    shadow_owner_reported = any(row['source'] == 'r30-gates-w1.tsv' and row['scope'] == 'gate'
                                and site(row['site_elf']) == '0642EE76' for row in source)
    if shadow_owner_reported:
        for row in source:
            if row['source'] == 'r30-gates-w6.tsv' and row['site_elf'] == '0642EE76':
                row['scope'] = 'forecast'  # preserve base stop; w1 owns current disposition
    if args.require_r30:
        empty = {f'r30-gates-w{i}.tsv' for i in range(1, 7)} - {row['source'] for row in source}
        if empty:
            parser.error('empty r30 inputs: ' + ', '.join(sorted(empty)))
    decisions = [] if args.without_witness or args.no_decisions else (
        args.decisions or ([] if args.historical_decisions else [DECISIONS]))
    if args.history and (args.history.resolve() == master.resolve()
                         or args.history.resolve() in {p.resolve() for p in tables}):
        parser.error('--history must not overwrite the master or a shard')
    aliases = reviewed_identities(source, args.aliases, args.tolerant)
    aliases, contract_pairs, unpaired = contract_supersessions(source, aliases)
    print(f'contract supersessions (r{CONTRACT_FROM_ROUND}+ pkg/site kept): {len(contract_pairs)} paired, '
          f'{len(unpaired)} unpaired revision rows kept separate')
    if args.supersessions:
        write_table(args.supersessions, ['revision', 'prior_identity', 'state'], [
            *({'revision': ref, 'prior_identity': ' | '.join(key), 'state': 'paired'}
              for ref, key in contract_pairs),
            *({'revision': ref, 'prior_identity': f'{n} unmatched prior identities in group',
               'state': 'unpaired'} for ref, n in unpaired)])
    source_refs = [row['history'] for row in source]
    original = [row.copy() for row in source] if args.history else []
    deferrals = reviewed_deferrals(source, args.deferrals, args.tolerant)
    print(f'owner deferrals: {len(deferrals)} applied')
    rows = reconcile(source, by_site, by_tag, decisions, args.historical_decisions,
                     tolerant=args.tolerant, aliases=aliases, deferrals=deferrals)
    verify_history(source_refs, rows)
    if args.history:
        write_table(args.history, COLS, original)
    write_table(master, COLS, rows)
    print(f'{len(tables)} tables / {len(source)} source rows -> {len(rows)} rows in {master}')
    print('tables:', ', '.join(p.name for p in tables))
    print('scope/status:', dict(sorted(Counter((r['scope'], r['fix_status']) for r in rows).items())))
    print('kind:', dict(sorted(Counter(r['kind'] for r in rows if r['scope'] in ACTIVE_SCOPES).items())))
    print('menu package\topen\twitness\tclosed\tcut-only open\tcut-only witness')
    menu_rows = [r for r in rows if r['scope'] in ACTIVE_SCOPES and r['fix_status'] != 'offmenu']
    per = Counter((r['pkg'], r['scope'], r['fix_status']) for r in menu_rows)
    for pkg in sorted({r['pkg'] for r in menu_rows}):
        counts = [per[pkg, scope, fix] for scope, fix in
                  [('gate', 'open'), ('gate', 'witness'), ('gate', 'closed'),
                   ('candidate', 'open'), ('candidate', 'witness')]]
        print(pkg, *counts, sep='\t')


if __name__ == '__main__':
    main()
