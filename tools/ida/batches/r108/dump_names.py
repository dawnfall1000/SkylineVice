# Read-only dump of every user-defined name and its repeatable comment from a PRIVATE copy.
import ida_loader, ida_nalt, ida_pro, ida_bytes, ida_name, ida_funcs, ida_auto, idautils, traceback
from pathlib import Path
out = Path('D:/SkylineVice/target/wk-r108-docs')
status = 1
try:
    opened = Path(ida_loader.get_path(ida_loader.PATH_TYPE_IDB)).resolve()
    assert opened == (out / 'retail-ro.i64').resolve(), opened  # private copy only
    assert ida_nalt.retrieve_input_file_sha256().hex() == '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
    ida_auto.auto_wait()
    n = 0
    with (out / 'db-names-pre.tsv').open('w', encoding='utf-8', newline='') as f:
        f.write('ea\tname\tuser\tfunc_head\trcmt\n')
        for ea, nm in idautils.Names():
            fl = ida_bytes.get_flags(ea)
            user = 1 if ida_bytes.has_user_name(fl) else 0
            fn = ida_funcs.get_func(ea)
            head = 1 if fn and fn.start_ea == ea else 0
            if head:
                c = ida_funcs.get_func_cmt(fn, True) or ''
            else:
                c = ida_bytes.get_cmt(ea, True) or ''
            c = c.replace('\\', '\\\\').replace('\t', '\\t').replace('\n', '\\n').replace('\r', '')
            f.write('%08X\t%s\t%d\t%d\t%s\n' % (ea, nm, user, head, c))
            n += 1
    print('names', n)
    status = 0
except BaseException:
    print(traceback.format_exc())
finally:
    ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(status)
