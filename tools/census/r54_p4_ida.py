"""Read retail service owners and xrefs from a disposable IDA copy only."""
from pathlib import Path
import traceback

import ida_auto
import ida_funcs
import ida_hexrays
import ida_pro
import idautils
import idc

SEEDS = '''0E428299 0E4282A8 0E428260 085C5A40 082EB610 085C04B0 065695C0
085C06E0 085C5880 085C1050 085C5B70 03883FE0 082D7000 082DE160 085C1A80
085AEF50 082D9420 0449FFC0 06574290 0262BC50 08F67DB0 08F67D70 08F67D30'''


def export(out, targets):
    wanted = set()
    with (out / 'xref.txt').open('w', encoding='utf-8') as fp:
        for ea in targets:
            print(f'\n{ea:08X} {idc.get_name(ea)}', file=fp)
            if ida_funcs.get_func(ea):
                wanted.add(ida_funcs.get_func(ea).start_ea)
            for x in idautils.XrefsTo(ea, 0):
                f = ida_funcs.get_func(x.frm)
                name = f'{f.start_ea:08X}' if f else '-'
                print(f'{x.frm:08X}\t{name}\t{x.type}\t{idc.GetDisasm(x.frm)}', file=fp)
                if f and f.size() <= 0x3000:
                    wanted.add(f.start_ea)
    ida_hexrays.init_hexrays_plugin()
    for ea in sorted(wanted):
        if ea >= 0x08F66000:
            continue
        try:
            text = str(ida_hexrays.decompile(ea))
        except Exception as exc:
            text = repr(exc)
        (out / f'{ea:08X}.c').write_text(text, encoding='utf-8')
        if ea in targets:
            lines = [f'{pc:08X} {idc.GetDisasm(pc)}' for pc in idautils.FuncItems(ea)]
            (out / f'{ea:08X}.asm').write_text('\n'.join(lines)+'\n', encoding='utf-8')


if __name__ == '__main__':
    assert Path(idc.get_idb_path()).parent.name == 'r54-p4'
    try:
        ida_auto.auto_wait()
        export(Path(idc.ARGV[1]), [int(x, 16) for x in (*SEEDS.split(), *idc.ARGV[2:])])
    except Exception:
        traceback.print_exc()
        ida_pro.qexit(1)
    ida_pro.qexit(0)
