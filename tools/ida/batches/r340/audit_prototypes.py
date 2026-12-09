"""Independently audit IDA 9.3 persisted/definitive function prototypes on a private copy."""
from collections import Counter
from pathlib import Path
import ida_auto
import ida_loader
import ida_nalt
import ida_pro
import ida_typeinf
import idautils
import idc
import json

ida_auto.auto_wait()
counts = Counter()
entries = []
for ea in idautils.Functions():
    flags = ida_nalt.get_aflags(ea)
    definite = bool(flags & ida_nalt.AFL_USERTI)
    assert definite == ida_nalt.is_userti(ea), hex(ea)
    counts['functions'] += 1
    if ida_nalt.has_ti(ea):
        counts['has_ti'] += 1
    if definite:
        counts['definitive'] += 1
        direct = ida_typeinf.tinfo_t()
        type_string = idc.get_type(ea)
        has_type = ida_nalt.get_tinfo(direct, ea)
        entries.append([f'{ea:08X}',type_string,str(direct) if has_type else None])
Path(idc.ARGV[1]).write_text(json.dumps(dict(counts=counts, entries=entries),indent=2)+'\n', encoding='utf-8')
ida_loader.set_database_flag(ida_loader.DBFL_KILL)
ida_pro.qexit(0)
