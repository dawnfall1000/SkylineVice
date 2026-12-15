"""IDA entry point. Apply to a byte-identical rehearsal before touching the canonical DB."""
from collections import Counter, defaultdict
import csv
import json
from pathlib import Path
import re
import traceback

import ida_auto
import ida_bytes
import ida_funcs
import ida_loader
import ida_name
import ida_nalt
import ida_pro
import idautils
import idc

ROOT = Path(__file__).resolve().parents[4]
D = ROOT / 'target/ida-live1names'
CANON = ROOT / '_decomp/ps5-retail/retail.i64'
OPEN = Path(ida_loader.get_path(ida_loader.PATH_TYPE_IDB)).resolve()
MODE = idc.ARGV[1]
M = json.loads((D/'manifest.json').read_text(encoding='utf-8'))
PLACEHOLDER = re.compile(r'(?:sub|loc|locret|unk|byte|word|dword|qword|xmmword|ymmword|zmmword|off|asc|stru|algn|def|jpt|flt|dbl|tbyte|j_sub|reference___stack_chk_guard)_[0-9A-Fa-f]+$')

def json_out(file, data):
    (D/file).write_text(json.dumps(data, ensure_ascii=False, indent=2)+'\n', encoding='utf-8')

def json_in(file):
    return json.loads((D/file).read_text(encoding='utf-8'))

def name(ea):
    return ida_name.get_name(ea) or ''

def comment(ea, kind, repeat):
    if kind == 'function':
        return ida_funcs.get_func_cmt(ida_funcs.get_func(ea), repeat) or ''
    return ida_bytes.get_cmt(ea, repeat) or ''

def set_comment(ea, kind, repeat, value):
    if kind == 'function':
        ok = ida_funcs.set_func_cmt(ida_funcs.get_func(ea), value, repeat)
    else:
        ok = ida_bytes.set_cmt(ea, value, repeat)
    assert ok and comment(ea, kind, repeat) == value, (hex(ea), kind, repeat, len(value), 'comment did not round-trip')

def owner(ea):
    f = ida_funcs.get_func(ea)
    return f.start_ea if f else None

def anchor(row):
    va = int(row['va'], 16)
    assert ida_bytes.is_mapped(va), (row['va'], 'unmapped')
    if row['kind'] == 'file':
        stock = bytes.fromhex(row['stock'])
        got = bytes(ida_bytes.get_original_byte(va+i) for i in range(len(stock)))
        assert stock == got, (row['va'], row['offset'], stock.hex(), got.hex())
        return 'ELF_BYTES_MATCH'
    assert all(ida_bytes.is_mapped(va+i) and (not ida_bytes.is_loaded(va+i) or ida_bytes.get_original_byte(va+i) == 0)
               for i in range(row['size'])), (row['va'], 'invalid ELF PT_LOAD zero-fill extent/content')
    return 'PT_LOAD_BSS_ZERO_OR_UNLOADED'

def snapshot(row):
    va = int(row['va'], 16)
    anchored = anchor(row)
    head = ida_bytes.get_item_head(va)
    f = owner(head)
    kind = 'function' if f == head else 'item'
    return dict(va=row['va'], ea=va, anchor=anchored, head=head, kind=kind, owner=f,
                name=name(va), head_name=name(head),
                repeat=comment(head, kind, True), regular=comment(head, kind, False),
                line_repeat=comment(head, 'item', True), line_regular=comment(head, 'item', False))

def contains(hay, word):
    return re.search(r'(?<!\w)'+re.escape(word)+r'(?!\w)', hay) is not None

def source_id(source):
    # Compact but unique; manifest and archived queues retain full paths.
    return source.removeprefix('target/').removeprefix('docs/engine/')

def joined(a, b):
    return a+'\n'+b if a else b

def append(head, kind, line):
    limit = 3800 if kind == 'function' else 1000
    for repeat in (True, False):
        out = joined(comment(head, kind, repeat), line)
        if len(out.encode('utf-8')) <= limit:
            set_comment(head, kind, repeat, out)
            return 'repeat' if repeat else 'regular'
    # Preserve both analyst comments and all origins; full evidence remains in manifest.
    # Keep a complete alias and source prefix on the head, not a silently clipped note.
    prefix, note = line.split(' | ', 1) if ' | ' in line else (line, '')
    for repeat in (False, True):
        old = comment(head, kind, repeat)
        core = joined(old, prefix+' | Full evidence in live1names manifest: ')
        room = limit-len(core.encode('utf-8'))
        if room >= 24 and note:
            extra = note.encode('utf-8')[:room-3].decode('utf-8', errors='ignore').rstrip()
            set_comment(head, kind, repeat, core+extra+'...')
            return ('regular' if not repeat else 'repeat')+'-excerpt'
    raise ValueError(f'{head:08X}: neither {kind} comment can fit provenance and role: {line}')

def change(row, before):
    va, head, kind = (before[k] for k in ('ea','head','kind'))
    old = name(va)
    names = list(dict.fromkeys(r['name'] for r in row['requests'] if r['name']))
    # Naming is conservative: no function creation or item splitting. Queued
    # candidates/site-only requests remain evidence comments, not certified symbols.
    candidates = [q['name'] for q in row['requests'] if q['name']
                  and 'candidate' not in (q['name']+' '+q['comment']).lower()
                  and 'queue only' not in q['comment'].lower()
                  and ('function' not in q['kinds'] and 'func' not in q['kinds']
                       or before['owner'] == va)]
    if candidates and va == head and (not old or PLACEHOLDER.fullmatch(old)) and old not in candidates:
        primary = candidates[0]
        dest = ida_name.get_name_ea(idc.BADADDR, primary)
        assert dest == idc.BADADDR, (row['va'], primary, f'already at {dest:08X}; review evidence')
        assert ida_name.set_name(va, primary, ida_name.SN_NOWARN | ida_name.SN_CHECK), (row['va'], primary)
        assert name(va) == primary, (row['va'], primary, name(va))
    new = name(va)
    effects = []
    for q in row['requests']:
        want, note = q['name'], q['comment']
        live = '\n'.join(comment(head, k, rpt) for k in dict.fromkeys((kind, 'item')) for rpt in (True, False))
        at = f' {va:08X} (+0x{va-head:X})' if va != head else ''
        # At an interior address an unrelated prior mention of this name is not evidence for
        # this site. Require the exact VA marker on an existing row before skipping it.
        text = live if va == head else '\n'.join(l for l in live.splitlines() if f'{va:08X}' in l)
        alias = want if want and want != new and not contains(text, want) else ''
        evidence = note if note and note not in text else ''
        if not (alias or evidence or old != new and want == new):
            continue
        src = '; '.join(source_id(s) for s in q['sources'])
        prefix = f'live1names [{src}]{at}' + (f' Role/alias: {alias}.' if alias else '')
        line = prefix + (' | '+evidence if evidence else '')
        effects.append(dict(where=append(head, kind, line), line=line, sources=q['sources']))
    return effects

def pseudo_scope(before, result):
    scope = defaultdict(set)
    renamed_functions = set()
    for a, b in zip(before, result):
        ea = a['ea']
        renamed = a['name'] != b['name']
        if (renamed or a['repeat'] != b['repeat'] or a['regular'] != b['regular']):
            if a['owner'] is not None:
                scope[a['owner']].add('owned annotation change')
            if renamed:
                for ref in idautils.XrefsTo(ea, 0):
                    if (f := owner(ref.frm)) is not None:
                        scope[f].add(f'reference to renamed {ea:08X}')
        if not renamed:
            continue
        if a['head'] == ea and a['kind'] == 'function':
            renamed_functions.add(ea)
            for ref in idautils.CodeRefsTo(ea, 0):
                if (f := owner(ref)) is not None:
                    scope[f].add(f'caller of {ea:08X}')
    # A renamed caller also changes the caller header of its direct callees. Match
    # the dump tool's 40-entry limit so unrelated files are not regenerated.
    for fea in sorted(renamed_functions):
        for ea in idautils.FuncItems(fea):
            if not ida_bytes.is_code(ida_bytes.get_full_flags(ea)):
                continue
            for dest in idautils.CodeRefsFrom(ea, 0):
                if owner(dest) == dest and any(owner(ref) == fea for ref in list(idautils.CodeRefsTo(dest, 0))[:40]):
                    scope[dest].add(f'caller header names {fea:08X}')
    return {f'{ea:08X}': sorted(why) for ea, why in sorted(scope.items())}

def verify(expected, output):
    actual = [snapshot(row) for row in M['rows']]
    assert len(actual) == len(expected)
    errors = [(x['va'], [k for k in x if x[k] != y[k]]) for x, y in zip(actual, expected) if x != y]
    assert not errors, errors
    with (D/output).open('w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t')
        w.writerow(('elf_va', 'final_name', 'comment_head', 'anchor', 'exact_name_and_comments'))
        for r in actual:
            w.writerow((r['va'],r['name'],f"{r['head']:08X}",r['anchor'],'PASS'))
    print(f'[{MODE}] {len(actual)}/{len(expected)} exact name/repeatable/regular matches')

rc = 1
try:
    assert MODE in ('trial', 'verify-trial', 'apply', 'verify'), MODE
    want_db = Path('C:/Users/n1ght/AppData/Local/Temp/SkylineVice-live1names/trial.i64') if MODE in ('trial', 'verify-trial') else CANON
    assert OPEN == want_db.resolve(), (OPEN, want_db)
    assert ida_nalt.retrieve_input_file_sha256().hex() == M['sha256']
    ida_auto.auto_wait()
    if MODE.startswith('verify'):
        verify(json_in('trial-result.json' if MODE == 'verify-trial' else 'apply-result.json'), MODE+'.tsv')
    else:
        before, failures = [], []
        for row in M['rows']:
            try:
                before.append(snapshot(row))
            except Exception as e:
                failures.append((row['va'], str(e)))
        assert not failures, failures
        if MODE == 'apply':
            assert (D/'verify-trial.tsv').is_file(), 'fresh trial verify missing'
            assert before == json_in('trial-before.json'), 'canonical pre-state differs from rehearsal'
        else:
            json_out('trial-before.json', before)
        effects = [change(r,s) for r,s in zip(M['rows'],before)]
        result = [snapshot(row) for row in M['rows']]
        scope = pseudo_scope(before, result)
        if MODE == 'apply':
            assert result == json_in('trial-result.json'), 'canonical annotations differ from rehearsal'
            assert scope == json_in('trial-pseudoc.json'), 'canonical pseudo scope differs from rehearsal'
        json_out(MODE+'-result.json', result)
        json_out(MODE+'-pseudoc.json', scope)
        with (D/(MODE+'-applied.tsv')).open('w', encoding='utf-8', newline='') as f:
            w = csv.writer(f, delimiter='\t')
            w.writerow(('elf_va','stock_offset','stock_bytes','anchor','name_before','name_after','comment_head','status','effects'))
            counts = Counter()
            for row, a, b, fx in zip(M['rows'], before, result, effects):
                status = 'renamed' if a['name'] != b['name'] else 'annotated' if fx else 'already-present'
                counts[status] += 1
                w.writerow((row['va'],row.get('offset'),row['stock'],a['anchor'],a['name'],b['name'],f"{a['head']:08X}",status,json.dumps(fx,ensure_ascii=False)))
        print(f'[{MODE}] {dict(counts)}; pseudo-C scope={len(scope)}')
    rc = 0
except BaseException:
    print(traceback.format_exc())
finally:
    if MODE == 'verify-trial' or rc:
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(rc)
