"""IDA batch apply (single writer). Usage:
  idat.exe -A -L<log> -S"<this.py> <apply.tsv> <receipt.json> <mark>" <db.i64>
apply.tsv columns: va (8-hex ELF VA), name (may be empty), comment.
Renames only auto-named addresses; keeps analyst names (new name goes to the repeatable comment as an
alias); never forces a taken name; appends comments; splits IDA-guessed data items that hide interior
globals (analyst/struct/code items get a '+off (VA): name' note on their head instead); second rename
pass for neighbours IDA re-covered; DBFL_KILL on any error so a partial batch is never saved.
Dry-run on a private copy first, then canonical; verify with ida_batch_verify.py.
"""
import csv, json, traceback
import ida_bytes, ida_funcs, ida_loader, ida_name, ida_nalt, ida_pro, idc

STOCK_ELF_SHA256 = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
csv.field_size_limit(1 << 30)
SRC, LOG, MARK = idc.ARGV[1], idc.ARGV[2], idc.ARGV[3]
NOSPLIT = lambda fl: ida_bytes.has_user_name(fl) or ida_bytes.is_struct(fl) or ida_bytes.is_code(fl)
stats = {'renamed': 0, 'kept_existing': 0, 'name_taken': 0, 'commented': 0, 'interior_noted': 0,
         'split_auto_items': 0, 'renamed_pass2': 0, 'errors': []}
status = 1
try:
    assert ida_nalt.retrieve_input_file_sha256().hex() == STOCK_ELF_SHA256
    rows = list(csv.DictReader(open(SRC, encoding='utf-8', newline=''), delimiter='\t'))
    for r in rows:
        ea = int(r['va'], 16)
        if not ida_bytes.is_mapped(ea):
            continue
        try:
            want = (r.get('name') or '').strip()
            head = ida_bytes.get_item_head(ea)
            if head != ea:
                if NOSPLIT(ida_bytes.get_flags(head)):
                    note = f"{MARK} +0x{ea - head:X} ({r['va']}): {want} " + (r.get('comment') or '').split('\n')[0][:300]
                    old = ida_bytes.get_cmt(head, True) or ''
                    if note not in old:
                        ida_bytes.set_cmt(head, (old + '\n' if old else '') + note, True)
                    stats['interior_noted'] += 1
                    continue
                ida_bytes.del_items(head, ida_bytes.DELIT_SIMPLE, ida_bytes.get_item_size(head))
                stats['split_auto_items'] += 1
            alias = ''
            if want and ida_name.get_name(ea) != want:
                if not ida_bytes.has_user_name(ida_bytes.get_flags(ea)):
                    other = ida_name.get_name_ea(idc.BADADDR, want)
                    if other not in (idc.BADADDR, ea):
                        stats['name_taken'] += 1
                        alias = f'{MARK} name {want} (taken by {other:08X})'
                    elif ida_name.set_name(ea, want, ida_name.SN_NOWARN | ida_name.SN_NOCHECK):
                        stats['renamed'] += 1
                    else:
                        alias = f'{MARK} name {want} (set_name refused)'
                else:
                    stats['kept_existing'] += 1
                    alias = f'{MARK} alias: {want}'
            text = '\n'.join(x for x in (alias, f"{MARK}: {r['comment']}" if r.get('comment') else '') if x)
            if not text:
                continue
            f = ida_funcs.get_func(ea)
            if f is not None and f.start_ea == ea:
                old = ida_funcs.get_func_cmt(f, True) or ''
                if MARK not in old:
                    ida_funcs.set_func_cmt(f, (old + '\n' if old else '') + text, True)
            else:
                old = ida_bytes.get_cmt(ea, True) or ''
                if MARK not in old:
                    ida_bytes.set_cmt(ea, (old + '\n' if old else '') + text, True)
            stats['commented'] += 1
        except Exception as e:
            stats['errors'].append(f"{r['va']}: {e}")
    for r in rows:  # pass 2: neighbours re-covered after a split
        want, ea = (r.get('name') or '').strip(), int(r['va'], 16)
        if not want or ida_name.get_name(ea) == want or not ida_bytes.is_mapped(ea):
            continue
        head = ida_bytes.get_item_head(ea)
        if head != ea and not NOSPLIT(ida_bytes.get_flags(head)):
            ida_bytes.del_items(head, ida_bytes.DELIT_SIMPLE, ida_bytes.get_item_size(head))
        if ida_bytes.get_item_head(ea) == ea and not ida_bytes.has_user_name(ida_bytes.get_flags(ea)) \
                and ida_name.get_name_ea(idc.BADADDR, want) in (idc.BADADDR, ea) \
                and ida_name.set_name(ea, want, ida_name.SN_NOWARN | ida_name.SN_NOCHECK):
            stats['renamed_pass2'] += 1
    stats['rows'] = len(rows)
    status = 0 if not stats['errors'] else 2
except BaseException:
    stats['errors'].append(traceback.format_exc())
finally:
    json.dump(stats, open(LOG, 'w', encoding='utf-8'), indent=1)
    print('APPLY', json.dumps({k: (len(v) if k == 'errors' else v) for k, v in stats.items()}))
    if status != 0:
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(status)
