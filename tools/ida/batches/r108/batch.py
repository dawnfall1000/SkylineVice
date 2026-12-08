import collections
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

D = Path('D:/SkylineVice/target/wk-r108-docs')
DB = Path('D:/SkylineVice/_decomp/ps5-retail/retail.i64')
opened = Path(ida_loader.get_path(ida_loader.PATH_TYPE_IDB))
mode = idc.ARGV[1]
M = json.loads((D/'manifest.json').read_text(encoding='utf-8'))
N = collections.Counter()

def get_cmt(kind, ea):
    if kind == 'func':
        return ida_funcs.get_func_cmt(ida_funcs.get_func(ea), True) or ''
    return ida_bytes.get_cmt(ea, True) or ''

def set_cmt(kind, ea, value):
    if kind == 'func':
        return ida_funcs.set_func_cmt(ida_funcs.get_func(ea), value, True)
    return ida_bytes.set_cmt(ea, value, True)

def current(ea):
    return ida_name.get_name(ea) or ''

def anchor(d):
    ea = int(d['va'],16)
    assert ida_bytes.is_mapped(ea), ('unmapped', d['va'])
    if 'refs' in d:
        live = {x.frm for x in idautils.XrefsTo(ea)}
        expected = {int(x,16) for x in d['refs']}
        assert expected <= live, (d['va'], 'missing toolkit xref', [hex(x) for x in expected-live])
    if d['kind'] == 'file':
        stock = bytes.fromhex(d['stock'])
        got = bytes(ida_bytes.get_original_byte(ea+i) for i in range(len(stock)))
        if got == stock:
            return 'ELF_BYTES_MATCH'
        raise ValueError(f'{d["va"]} file offset {d["offset"]:#x}: IDA original {got.hex()} != stock {stock.hex()}')
    vals = [ida_bytes.get_original_byte(ea+i) if ida_bytes.is_loaded(ea+i) else 0 for i in range(d['size'])]
    if not any(vals):
        return 'PT_LOAD_BSS_ZERO_OR_UNLOADED'
    raise ValueError(f'{d["va"]}: nonzero original IDA BSS bytes {vals}')

def state(d, anchor_state):
    ea = int(d['va'],16)
    head = ida_bytes.get_item_head(ea)
    f = ida_funcs.get_func(head)
    kind = 'func' if f and f.start_ea == head else 'item'
    cur = current(ea)
    before = get_cmt(kind,head)
    other = get_cmt('item', head) if kind == 'func' else ''
    return dict(va=d['va'], ea=ea, head=head, kind=kind, anchor_state=anchor_state,
                old_name=cur, head_name=current(head), old_comment=before, other_comment=other)

def change(d, s):
    ea, head, kind, cur = (s[k] for k in ('ea','head','kind','old_name'))
    old = get_cmt(kind,head)
    other = get_cmt('item',head) if kind == 'func' else ''
    names = list(dict.fromkeys(r['name'] for r in d['requests'] if r['name']))
    added = []
    new = cur
    status = 'comment-only'
    if names:
        status = 'name-unchanged'
        auto = not cur or bool(re.fullmatch(r'(?:sub|loc|locret|unk|byte|word|dword|qword|xmmword|ymmword|zmmword|off|asc|stru|algn|def|jpt|flt|dbl|tbyte)_[0-9A-Fa-f]+', cur)) or bool(re.fullmatch(r'reference___stack_chk_guard_[0-9a-f]+', cur))
        # Do not split existing items or replace non-placeholder labels.
        if ea == head and auto and cur not in names:
            for want in names:
                if not any(r['name']==want and (not r['only'] or r['only']==cur) for r in d['requests']):
                    continue
                if ida_name.get_name_ea(idc.BADADDR,want) != idc.BADADDR:
                    continue
                if ida_name.set_name(ea, want, ida_name.SN_NOWARN | ida_name.SN_CHECK):
                    new = current(ea)
                    assert new == want, (d['va'], want, new)
                    status = 'renamed'
                    break
    prefix = f'ELF {ea:08X} (+0x{ea-head:X}): ' if ea!=head else ''
    for r in d['requests']:
        want, note = r['name'], r['comment']
        source = '/'.join(r['sources'])
        hay = old+'\n'+other+'\n'+'\n'.join(added)
        n = want if want and want != new and not re.search(r'(?<!\w)'+re.escape(want)+r'(?!\w)', hay) else ''
        c = note if note and note not in hay else ''
        if n or c:
            line = f'r108 [{source}] {prefix}' + (f'Role/alias: {n}. ' if n else '') + c
            line = line.rstrip()
            if len(line) > 420:
                line = line[:417].rstrip() + '...'
            added.append(line)
    # IDA truncates long instruction/data comments: fit the additions into a budget, trimming the longest line first.
    limit = 1000 if kind == 'item' else 3800
    truncated = False
    def total():
        return len('\n'.join(x for x in (old,*added) if x))
    overflow = False
    original_added = list(added)
    while added and total() > limit:
        i = max(range(len(added)), key=lambda k: len(added[k]))
        excess = total() - limit
        keep = max(180, len(added[i]) - excess - 3)
        if keep >= len(added[i]) - 3:
            # The existing repeatable comment is already at IDA's length limit: keep it intact and
            # record the r108 additions in the regular (non-repeatable) comment of the same head.
            overflow = True
            break
        added[i] = added[i][:keep].rstrip() + '...'
        truncated = True
    if overflow:
        added = original_added
        truncated = False
        oldreg = ida_bytes.get_cmt(head, False) or ''
        reg = '\n'.join(x for x in (oldreg, *added) if x)
        assert ida_bytes.set_cmt(head, reg, False), (d['va'], 'set regular cmt failed')
        assert (ida_bytes.get_cmt(head, False) or '') == reg, (d['va'], 'regular comment truncation')
    else:
        value = '\n'.join(x for x in (old,*added) if x)
        if added:
            assert set_cmt(kind,head,value), (d['va'], kind, f'{head:X}', 'set_cmt failed')
            assert get_cmt(kind,head) == value, (d['va'], kind, 'comment mutation or truncation')
    if names and new not in names:
        status = 'alias-on-head' if ea!=head else 'alias-preserved-name'
    if overflow:
        status += '+regular-comment-overflow'
    return dict(s, final_name=new, final_comment=get_cmt(kind,head), final_regular=ida_bytes.get_cmt(head, False) or '',
                added=added, names=names, status=status, truncated=truncated, overflow=overflow,
                sources=sorted({src for r in d['requests'] for src in r['sources']}))

def verify_row(d, s, get_anchor=True):
    if get_anchor:
        assert anchor(d)==s['anchor_state']
    ea, head, kind = (s[k] for k in ('ea','head','kind'))
    assert current(ea)==s['final_name'], (d['va'],current(ea),s['final_name'])
    assert get_cmt(kind,head)==s['final_comment'], (d['va'],f'{head:X}', 'wrong exact repeatable comment')
    assert (ida_bytes.get_cmt(head, False) or '')==s.get('final_regular',''), (d['va'],f'{head:X}', 'wrong exact regular comment')
    comments = get_cmt(kind,head)+'\n'+(get_cmt('item', head) if kind=='func' else '')
    if s.get('overflow'):
        comments += '\n' + (ida_bytes.get_cmt(head, False) or '')
    for r in d['requests']:
        want, note = r['name'], r['comment']
        assert not want or want==s['final_name'] or re.search(r'(?<!\w)'+re.escape(want)+r'(?!\w)',comments), (d['va'],want)
        assert not note or note in comments or (s.get('truncated') and note[:60] in comments), (d['va'],note)

status = 1
try:
    assert mode in ('trial','verify-trial','apply','verify','verify-copy'), mode
    checks = {'trial': D/'retail-ro.i64', 'verify-trial': D/'retail-ro.i64', 'verify-copy': D/'verify-final.i64'}
    assert opened.resolve()==checks.get(mode, DB).resolve(), opened
    assert ida_nalt.retrieve_input_file_sha256().hex() == M['sha256']
    ida_auto.auto_wait()
    print(f'[{mode}] {opened} input hash {M["sha256"]}')
    if mode in ('verify','verify-copy','verify-trial'):
        prior = json.loads((D/('trial-result.json' if mode=='verify-trial' else 'applied.json')).read_text(encoding='utf-8'))
        assert len(prior)==len(M['rows'])
        report = {'verify':'verified.tsv','verify-copy':'verified-final.tsv','verify-trial':'verified-trial.tsv'}[mode]
        with (D/report).open('w',newline='',encoding='utf-8') as f:
            w = csv.writer(f, delimiter='\t')
            w.writerow(('elf_va','name','comment_location','anchor','result'))
            for d,s in zip(M['rows'],prior):
                assert d['va']==s['va']
                verify_row(d,s)
                w.writerow((s['va'],s['final_name'],f'{s["kind"]}:{s["head"]:08X}',s['anchor_state'],'PASS'))
                N['verified'] += 1
    else:
        # Collect every mismatch before mutation. The exact canonical pre-state must match the private trial.
        avail = []
        failed = []
        for d in M['rows']:
            try:
                avail.append(state(d,anchor(d)))
            except Exception as exc:
                failed.append(str(exc))
        if failed:
            raise ValueError('\n'.join(failed))
        if mode=='apply':
            assert avail == json.loads((D/'trial-before.json').read_text(encoding='utf-8')), 'canonical pre-state differs from trial'
        else:
            (D/'trial-before.json').write_text(json.dumps(avail,ensure_ascii=False),encoding='utf-8')
        result = [change(d,s) for d,s in zip(M['rows'],avail)]
        for d,s in zip(M['rows'],result):
            s['final_comment'] = get_cmt(s['kind'],s['head'])
            s['final_regular'] = ida_bytes.get_cmt(s['head'], False) or ''
            verify_row(d,s,False)
            N[s['status']] += 1
            N['comments-appended' if s['added'] else 'already-accounted'] += 1
            N[s['anchor_state']] += 1
        if mode=='apply':
            assert result == json.loads((D/'trial-result.json').read_text(encoding='utf-8')), 'canonical result differs from trial'
            (D/'applied.json').write_text(json.dumps(result,ensure_ascii=False),encoding='utf-8')
            with (D/'applied.tsv').open('w',newline='',encoding='utf-8') as f:
                w = csv.writer(f,delimiter='\t')
                w.writerow(('elf_va','stock_file_offset','stock_bytes','anchor','name_before','name_after','requested_names','comment_location','status','sources','added_repeatable_comments_json'))
                for d,s in zip(M['rows'],result):
                    w.writerow((d['va'],d.get('offset'),d['stock'],s['anchor_state'],s['old_name'],s['final_name'],';'.join(s['names']),f'{s["kind"]}:{s["head"]:08X}',s['status'],';'.join(s['sources']),json.dumps(s['added'],ensure_ascii=False)))
        else:
            (D/'trial-result.json').write_text(json.dumps(result,ensure_ascii=False),encoding='utf-8')
    status = 0
except BaseException:
    print(traceback.format_exc())
finally:
    print(f'[{mode}] exit={status} counts={dict(N)} rows={len(M["rows"])}')
    if mode in ('verify-copy', 'verify-trial') and opened.resolve() != DB.resolve():
        # Private copies only: discard the unpacked database instead of saving it.
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(status)
