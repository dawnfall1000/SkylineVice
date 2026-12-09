"""Export everything analysts added to an IDA database as text, so the knowledge lives in git and the
database is a build product. Run under idat on a private copy (never the canonical file):

  idat -A -L<log> -S"tools/ida/export-db/export_db.py <out_dir>" <copy>/retail-ro.i64

Writes: names.tsv (va, name, kind), comments.tsv (va, kind, text), prototypes.tsv (va, type string),
types.h (local types). Sets DBFL_KILL: the copy is not modified. Re-apply with apply_db.py."""
import os, idc, idautils, ida_auto, ida_bytes, ida_funcs, ida_loader, ida_name, ida_pro, ida_typeinf, ida_nalt
out = idc.ARGV[1]; os.makedirs(out, exist_ok=True)
ida_auto.auto_wait()
def esc(s): return s.replace('\\', '\\\\').replace('\t', '\\t').replace('\r', '').replace('\n', '\\n')
with open(os.path.join(out, 'names.tsv'), 'w', encoding='utf-8', newline='\n') as f:
    f.write('va\tname\tkind\n')
    for ea, name in idautils.Names():
        flags = ida_bytes.get_full_flags(ea)
        if not ida_bytes.has_user_name(flags): continue
        kind = 'function' if ida_funcs.get_func(ea) and ida_funcs.get_func(ea).start_ea == ea else ('code' if ida_bytes.is_code(flags) else 'data')
        f.write('%08X\t%s\t%s\n' % (ea, name, kind))
with open(os.path.join(out, 'comments.tsv'), 'w', encoding='utf-8', newline='\n') as f:
    f.write('va\tkind\ttext\n')
    for fea in idautils.Functions():
        for rpt, kind in ((0, 'func'), (1, 'func_rpt')):
            c = idc.get_func_cmt(fea, rpt)
            if c: f.write('%08X\t%s\t%s\n' % (fea, kind, esc(c)))
    seg = ida_bytes.next_head(0, idc.BADADDR)
    ea = seg
    while ea != idc.BADADDR:
        if ida_bytes.has_cmt(ida_bytes.get_full_flags(ea)):
            for rpt, kind in ((0, 'line'), (1, 'line_rpt')):
                c = ida_bytes.get_cmt(ea, rpt)
                if c: f.write('%08X\t%s\t%s\n' % (ea, kind, esc(c)))
        ea = ida_bytes.next_head(ea, idc.BADADDR)
with open(os.path.join(out, 'prototypes.tsv'), 'w', encoding='utf-8', newline='\n') as f:
    f.write('va\ttype\n')
    for fea in idautils.Functions():
        if ida_nalt.is_userti(fea) if hasattr(ida_nalt, 'is_userti') else False:
            t = idc.get_type(fea)
            if t: f.write('%08X\t%s\n' % (fea, esc(t)))
til = ida_typeinf.get_idati()
with open(os.path.join(out, 'types.h'), 'w', encoding='utf-8', newline='\n') as f:
    lines = []
    ida_typeinf.print_decls(lambda s: lines.append(s) or 0, til, None, ida_typeinf.PDF_INCL_DEPS | ida_typeinf.PDF_DEF_FWD) if False else None
    n = ida_typeinf.get_ordinal_limit(til) if hasattr(ida_typeinf, 'get_ordinal_limit') else ida_typeinf.get_ordinal_qty(til)
    for o in range(1, n):
        tif = ida_typeinf.tinfo_t()
        if tif.get_numbered_type(til, o):
            try:
                f.write(tif._print(None, ida_typeinf.PRTYPE_DEF | ida_typeinf.PRTYPE_MULTI | ida_typeinf.PRTYPE_TYPE | ida_typeinf.PRTYPE_SEMI) + '\n')
            except Exception as e:
                f.write('// ordinal %d: %s\n' % (o, e))
open(os.path.join(out, 'export.done'), 'w').write('ok')
ida_loader.set_database_flag(ida_loader.DBFL_KILL); ida_pro.qexit(0)
