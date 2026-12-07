"""Read explicit, owner-reviewed menu probe fragments, never debugger scripts."""
import json
import re

from r25_witness_gen import W

OWNERS = {'a1', 'a3', 'a4', 'a8', 'a10', 'n5'}
TOKEN = re.compile(r'[A-Za-z][A-Za-z0-9_]*\Z')
EXPR = re.compile(r'[A-Za-z0-9@+*/%<>=!&| (),-]+\Z')
# Only the six startup-group callback/DEC receipts need the full counted budget.
A3_COUNTED_TAGS = {'sched_inline_callback_ret', 'sched_counted_inline_primary',
                   'sched_counted_inline_local', 'sched_counted_inline_credit',
                   'sched_counted_inline_queued', 'sched_counted_inline_secondary'}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def expression(value, resolve):
    # Owner-reviewed MASM expressions, with no command separators, control
    # commands, strings, or pseudo-register state (the emitter owns counters).
    require(isinstance(value, str), f'invalid MASM expression: {value!r}')
    value = re.sub(r'@svsym\(([A-Za-z_][A-Za-z_0-9.:+@$?<>-]*)\)',
                   lambda m: f'{resolve(m[1]) + 0x10000:#x}', value)
    require(EXPR.fullmatch(value) and '@svsym' not in value, f'invalid MASM expression: {value!r}')
    return value


def read_fragments(paths, base, resolve):
    """Return extra W records and a provenance ledger; refuse unknown collisions."""
    known = {(w.pkg, w.site, w.tag): w for w in base}
    owners, additions, ledger = set(), [], []
    for path in paths:
        try:
            src = json.loads(path.read_text(encoding='utf-8-sig'))
            owner = src['owner']
            require(owner in OWNERS and owner not in owners, f'invalid or repeated owner: {owner}')
            require(set(src) == {'version', 'owner', 'evidence', 'reads'} and src['version'] == 1,
                    'expected version 1 owner/evidence/reads fragment')
            require(isinstance(src['evidence'], str) and src['evidence'].strip(), 'missing evidence')
            require(isinstance(src['reads'], list) and src['reads'], 'declare at least one read or disposition')
            owners.add(owner)
            seen = set()
            for row in src['reads']:
                mode = row['mode']
                why = row['note']
                require(isinstance(why, str) and why.strip(), 'read requires a note')
                if mode == 'reuse':
                    key = (row['pkg'], resolve(row['site']), row['tag'])
                    require(set(row) == {'mode', 'pkg', 'site', 'tag', 'fields', 'note'}, 'unexpected reuse fields')
                    require(key in known, f'unknown baseline read {key}')
                    fields = row['fields']
                    require(isinstance(fields, list) and fields and
                            set(fields) <= {n for n, _, _ in known[key].fields}, f'missing reuse fields at {key}')
                    label = f'{key[0]}/{key[1]:08X}/{key[2]}'
                elif mode == 'probe':
                    require(set(row) <= {'mode', 'site', 'tag', 'expect', 'fields', 'budget', 'condition', 'note'},
                            'unexpected probe fields')
                    site, tag = resolve(row['site']), row['tag']
                    require(TOKEN.fullmatch(tag), 'invalid tag')
                    require(isinstance(row['expect'], str) and row['expect'].strip(), 'missing stock instruction')
                    budget = row.get('budget', 1)
                    ceiling = 255 if owner == 'a3' and tag in A3_COUNTED_TAGS and row.get('condition') else 32
                    require(type(budget) is int and 1 <= budget <= ceiling, f'budget must be 1..{ceiling}')
                    fields = []
                    for field in row['fields']:
                        name, expr, fmt = field
                        require(TOKEN.fullmatch(name) and fmt in ('p', 'x'), f'invalid field {field!r}')
                        fields.append((name, expression(expr, resolve), fmt))
                    require(len({f[0] for f in fields}) == len(fields), 'duplicate output field')
                    label = f'{owner}/{site:08X}/{tag}'
                    condition = expression(row['condition'], resolve) if 'condition' in row else None
                    additions.append(W(owner, site, tag, fields=fields, budget=budget, cond=condition,
                                       expect=row['expect'], note=why))
                elif mode in ('native', 'no-extra'):
                    require(set(row) == {'mode', 'receipt', 'note'}, 'unexpected disposition fields')
                    label = row['receipt']
                    require(isinstance(label, str) and label.strip(), 'identify the concrete receipt or coverage/removal')
                else:
                    raise ValueError(f'unknown read mode {mode!r}')
                require((mode, label) not in seen, f'duplicate declaration: {label}')
                seen.add((mode, label))
                ledger.append((owner, path.as_posix(), src['evidence'], mode, label, why))
        except (OSError, KeyError, TypeError, ValueError) as exc:
            raise ValueError(f'{path}: {exc}') from exc
    require(owners == OWNERS, 'missing owner fragments: ' + ', '.join(sorted(OWNERS - owners)))
    return additions, ledger
