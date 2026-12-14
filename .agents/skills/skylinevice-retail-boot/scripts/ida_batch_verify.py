"""Read-only reopen check for ida_batch_apply.py. Usage:
  idat.exe -A -L<log> -S"<this.py> <apply.tsv> <out.json> <mark>" <db.i64>
Counts names present (as the name, or recorded in the comment as alias/taken) and comments carrying
<mark>; interior entries are accepted via their '(VA)' note on the item head. Never saves (DBFL_KILL).
"""
import csv, json, traceback
import ida_bytes, ida_funcs, ida_loader, ida_name, ida_nalt, ida_pro, idc

csv.field_size_limit(1 << 30)
SRC, OUT, MARK = idc.ARGV[1], idc.ARGV[2], idc.ARGV[3]
out = {'names_ok': 0, 'names_missing': [], 'comments_ok': 0, 'comments_missing': []}
status = 1
try:
    assert ida_nalt.retrieve_input_file_sha256().hex() == '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
    for r in csv.DictReader(open(SRC, encoding='utf-8', newline=''), delimiter='\t'):
        ea = int(r['va'], 16)
        if not ida_bytes.is_mapped(ea):
            continue
        want = (r.get('name') or '').strip()
        head = ida_bytes.get_item_head(ea)
        if head != ea and f"({r['va']})" in (ida_bytes.get_cmt(head, True) or ''):
            out['names_ok'] += bool(want)
            out['comments_ok'] += 1
            continue
        f = ida_funcs.get_func(ea)
        cmt = (ida_funcs.get_func_cmt(f, True) if f is not None and f.start_ea == ea else ida_bytes.get_cmt(ea, True)) or ''
        if want:
            if ida_name.get_name(ea) == want or want in cmt:
                out['names_ok'] += 1
            else:
                out['names_missing'].append(r['va'])
        if MARK in cmt:
            out['comments_ok'] += 1
        elif want or r.get('comment'):
            out['comments_missing'].append(r['va'])
    status = 0 if not out['names_missing'] and not out['comments_missing'] else 2
except BaseException:
    out['error'] = traceback.format_exc()
finally:
    json.dump(out, open(OUT, 'w', encoding='utf-8'), indent=1)
    print('VERIFY', json.dumps({k: (len(v) if isinstance(v, list) else v) for k, v in out.items()}))
    ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(status)
