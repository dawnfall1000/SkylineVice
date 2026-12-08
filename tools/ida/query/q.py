"""Generic private-IDA query. argv: out_path, then items:
  d:<hex>   decompile function containing ea (fallback: disassembly)
  a:<hex>:<n> disassemble n instructions from ea
  x:<hex>   xrefs to ea (code+data), with containing function
  v:<hex>:<n> dump n qword slots from ea with target names
Run under idat on a private copy of the canonical database, see README.md. The input must be the retail ELF
(sha256 prefix 8864ed04; override with the environment variable SV_IDA_SHA256_PREFIX). Always sets DBFL_KILL so the
copy is discarded on exit.
"""
import os
import ida_bytes, ida_funcs, ida_loader, ida_nalt, ida_pro, idautils, idc, ida_auto, ida_hexrays, ida_name, traceback

args = idc.ARGV[1:]
out_path = args[0]
status = 1
with open(out_path, 'w', encoding='utf-8') as out:
    def emit(*values):
        print(*values, file=out, flush=True)

    def line(ea):
        size = ida_bytes.get_item_size(ea)
        raw = ida_bytes.get_bytes(ea, size)
        fn = ida_funcs.get_func(ea)
        return f'{ea:08X} {raw.hex() if raw else "?"} {(idc.generate_disasm_line(ea, 0) or "").split(";")[0]} [{idc.get_func_name(ea)}, {fn.start_ea if fn else 0:08X}]'

    try:
        ida_auto.auto_wait()
        assert bytes(ida_nalt.retrieve_input_file_sha256()).hex().startswith(os.environ.get('SV_IDA_SHA256_PREFIX', '8864ed04')), 'not the retail ELF database'
        ida_hexrays.init_hexrays_plugin()
        for item in args[1:]:
            parts = item.split(':')
            kind, ea = parts[0], int(parts[1], 16)
            emit(f'===== {item}')
            if kind == 'd':
                fn = ida_funcs.get_func(ea)
                if not fn:
                    emit('no function'); continue
                emit(f'function {fn.start_ea:08X}..{fn.end_ea:08X} {idc.get_func_name(ea)}')
                try:
                    cf = ida_hexrays.decompile(fn.start_ea)
                    emit(str(cf))
                except Exception as e:
                    emit('decompile failed', e)
                    cur = fn.start_ea
                    while cur < fn.end_ea and cur != idc.BADADDR:
                        emit(line(cur)); cur = idc.next_head(cur, fn.end_ea)
            elif kind == 'a':
                n = int(parts[2]); cur = ea
                for _ in range(n):
                    emit(line(cur)); cur = idc.next_head(cur)
                    if cur == idc.BADADDR: break
            elif kind == 'x':
                emit(line(ea))
                for x in idautils.XrefsTo(ea, 0):
                    emit('  ', x.type, line(x.frm))
            elif kind == 'v':
                n = int(parts[2])
                for i in range(n):
                    slot = ea + 8 * i
                    tgt = ida_bytes.get_qword(slot)
                    emit(f'{slot:08X} +{8*i:03X} -> {tgt:08X} {ida_name.get_name(tgt) or idc.get_func_name(tgt)}')
        status = 0
    except Exception:
        emit(traceback.format_exc())
    finally:
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
ida_pro.qexit(status)
