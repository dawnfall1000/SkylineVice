"""Apply a text export (names.tsv, comments.tsv from export_db.py, or any table in the same format,
e.g. an agent's <chunk>-names.tsv with columns va, name, kind, comment) to an IDA database.

  idat -A -L<log> -S"tools/ida/export-db/apply_db.py <dir-or-names.tsv> [save]" <db>.i64

Without `save` the database is discarded (dry run, prints counts); with `save` it is saved.
Existing identical names are skipped; a different existing user name is kept and reported unless the
row's kind column ends with '!' (force)."""
import os, idc, ida_auto, ida_bytes, ida_funcs, ida_loader, ida_name, ida_pro
src = idc.ARGV[1]; save = len(idc.ARGV) > 2 and idc.ARGV[2] == 'save'
ida_auto.auto_wait()
def unesc(s): return s.replace('\\n', '\n').replace('\\t', '\t').replace('\\\\', '\\')
files = [os.path.join(src, n) for n in ('names.tsv', 'comments.tsv')] if os.path.isdir(src) else [src]
stats = dict(named=0, same=0, kept=0, failed=0, comments=0)
report = open((src if os.path.isdir(src) else os.path.dirname(src)) + '/apply-report.txt', 'w', encoding='utf-8')
for path in files:
    if not os.path.exists(path): continue
    rows = open(path, encoding='utf-8').read().split('\n')
    head = rows[0].split('\t')
    for line in rows[1:]:
        if not line.strip(): continue
        p = line.split('\t'); ea = int(p[0], 16)
        if head[:3] == ['va', 'kind', 'text']:
            kind, text = p[1], unesc(p[2])
            if kind.startswith('func'): idc.set_func_cmt(ea, text, 1 if kind.endswith('rpt') else 0)
            else: ida_bytes.set_cmt(ea, text, 1 if kind.endswith('rpt') else 0)
            stats['comments'] += 1; continue
        name = p[1]; kind = p[2] if len(p) > 2 else ''
        cur = ida_name.get_name(ea)
        if cur == name: stats['same'] += 1
        elif cur and ida_bytes.has_user_name(ida_bytes.get_full_flags(ea)) and not kind.endswith('!'):
            stats['kept'] += 1; report.write('kept %08X %s (wanted %s)\n' % (ea, cur, name))
        elif ida_name.set_name(ea, name, ida_name.SN_NOWARN | ida_name.SN_FORCE): stats['named'] += 1
        else: stats['failed'] += 1; report.write('failed %08X %s\n' % (ea, name))
        if len(p) > 3 and p[3].strip():
            (idc.set_func_cmt(ea, unesc(p[3]), 1) if ida_funcs.get_func(ea) and ida_funcs.get_func(ea).start_ea == ea else ida_bytes.set_cmt(ea, unesc(p[3]), 1))
            stats['comments'] += 1
report.write(str(stats) + '\n'); report.close(); print(stats)
if not save: ida_loader.set_database_flag(ida_loader.DBFL_KILL)
ida_pro.qexit(0)
