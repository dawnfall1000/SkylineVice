"""Dump user-authored IDA annotations for merge checks (read-only).

Run headless:
  idat.exe -A -L<log> -S"dump_user_annotations.py <out.tsv>" <db.i64>

Writes one TSV row per annotation: kind, ea (hex), value. Kinds:
  name    user-defined name (has_user_name)
  cmt     regular comment
  rcmt    repeatable comment
  fcmt    function comment, frcmt repeatable function comment
  type    user-set prototype/type string at a named address
The database is discarded on exit (DBFL_KILL); nothing is saved.
"""

import sys

import ida_auto
import ida_bytes
import ida_funcs
import ida_ida
import ida_loader
import ida_name
import ida_nalt
import ida_pro
import ida_typeinf
import idautils


def esc(text):
    return text.replace("\\", "\\\\").replace("\t", "\\t").replace("\n", "\\n").replace("\r", "\\r")


def main():
    out_path = idc_argv()[1]
    ida_auto.auto_wait()
    rows = []
    for ea, name in idautils.Names():
        if ida_bytes.has_user_name(ida_bytes.get_flags(ea)):
            rows.append(("name", ea, name))
            tif = ida_typeinf.tinfo_t()
            if ida_nalt.get_tinfo(tif, ea):
                rows.append(("type", ea, str(tif)))
    ea = ida_ida.inf_get_min_ea()
    end = ida_ida.inf_get_max_ea()
    while True:
        ea = ida_bytes.next_that(ea, end, ida_bytes.has_cmt)
        if ea == ida_idaapi_badaddr() or ea >= end:
            break
        for kind, rep in (("cmt", False), ("rcmt", True)):
            text = ida_bytes.get_cmt(ea, rep)
            if text:
                rows.append((kind, ea, text))
    for fea in idautils.Functions():
        func = ida_funcs.get_func(fea)
        for kind, rep in (("fcmt", False), ("frcmt", True)):
            text = ida_funcs.get_func_cmt(func, rep)
            if text:
                rows.append((kind, fea, text))
    rows.sort(key=lambda row: (row[1], row[0], row[2]))
    with open(out_path, "w", encoding="utf-8", newline="\n") as out:
        for kind, row_ea, value in rows:
            out.write(f"{kind}\t{row_ea:X}\t{esc(value)}\n")


def idc_argv():
    import idc

    return idc.ARGV


def ida_idaapi_badaddr():
    import ida_idaapi

    return ida_idaapi.BADADDR


try:
    main()
finally:
    ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(0)
