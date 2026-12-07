"""Private IDA copy only: export row-189 d2 direct paths, CFG and xrefs.

Set SKYLINEVICE_D2_OUT to the wk-r37-d2 directory, then run headless IDA
with -A and -S pointing to this script. The canonical database is not opened
or saved; the private working files are discarded on qexit.
"""

import collections
import csv
import json
import os
from pathlib import Path
import ida_auto
import ida_funcs
import ida_gdl
import ida_loader
import ida_pro
import ida_xref
import idautils
import idc

OUT = Path(os.environ.get('SKYLINEVICE_D2_OUT', 'D:/SkylineVice/target/wk-r37-d2'))
ROOTS = (0x03C5E130, 0x03C589F0)


def main():
    ida_auto.auto_wait()
    with (OUT.parent/'census/r24-gates-master.tsv').open(encoding='utf-8-sig') as file:
        rows = [r for r in csv.DictReader(file, delimiter='\t') if r['pkg'] == 'v3' and any(r['root'].endswith(f'{root:08X}') for root in ROOTS)]
    funcs = sorted({int(r['function'].split()[0], 16) for r in rows})
    cache = {}
    def edges(va):
        if va in cache:
            return cache[va]
        fun = ida_funcs.get_func(va)
        direct, indirect = [], []
        if fun and va == fun.start_ea:
            for site in idautils.FuncItems(va):
                mnemonic = idc.print_insn_mnem(site)
                if mnemonic not in ('call', 'jmp'):
                    continue
                targets = [x.to for x in idautils.XrefsFrom(site, ida_xref.XREF_FAR) if x.type in (ida_xref.fl_CN, ida_xref.fl_CF, ida_xref.fl_JN, ida_xref.fl_JF)]
                for dest in targets:
                    child = ida_funcs.get_func(dest)
                    if child and child.start_ea == dest and (dest != va or mnemonic == 'call'):
                        direct.append((site, dest))
                if not targets:
                    indirect.append((site, idc.print_operand(site, 0)))
        cache[va] = direct, indirect
        return cache[va]

    def walk(root, exclude=()):
        parents = {root: None}
        q = collections.deque([root])
        while q:
            va = q.popleft()
            for call, dest in edges(va)[0]:
                if dest not in parents and call not in exclude:
                    parents[dest] = (va, call)
                    q.append(dest)
        return parents

    def chain(p, addr):
        if addr not in p:
            return None
        seq = []
        while p[addr] is not None:
            old, site = p[addr]
            seq.append(f'{old:08X}@{site:08X}>{addr:08X}')
            addr = old
        return list(reversed(seq))

    result = {}
    for root in ROOTS:
        dest_fns = sorted({int(r['function'].split()[0],16) for r in rows if r['root'].endswith(f'{root:08X}')})
        direct = walk(root)
        if root == ROOTS[0]:
            pruned = walk(root, (0x03C5E18D,))
        else:
            pruned = walk(root, (0x03C58A21,))
        result[f'{root:08X}'] = {f'{a:08X}': [chain(direct, a), chain(pruned, a)] for a in dest_fns}
        result[f'{root:08X} topology'] = {f'{a:08X}': edges(a) for a in (root, *dest_fns)}
    result['named'] = {f'{a:08X}': ida_funcs.get_func_name(a) for a in list(cache) if a in funcs or a in ROOTS or a in (0x021D14A0,0x0397F1E0,0x01839C80,0x0252FE80,0x06414960)}
    result['focus'] = {}
    focus = [0x064149E0, 0x0E7912B0,0x0BE3CE20,0x0BE44C90,0x03C589F0,0x03C5E130,
             0x021D14A0,0x0B3D2150,0x0BE45790,0x0BE45798,0x0BE457A0,0x0BE457A8,
             0x0BE44D20,0x0BE44D28,0x0BE44DB8,0x0E3B51E0,0x0E6B6F78,0x0022AA90,0x00240EF0,
             0x0BE45580,0x0BE45588,0x0BE456C8,0x0BE456D0,0x0BE456D8,0x0BE456E0,0x06419A30,
             0x0BE454C0,0x0BE454D0,0x0BE45510,0x0BE45518,0x0BE45370,0x03C58E59,0x0E7912B0]
    for addr in focus:
        result['focus'][f'{addr:08X}'] = {'name':idc.get_name(addr), 'incoming':[(x.frm,x.type,ida_funcs.get_func_name(x.frm)) for x in idautils.XrefsTo(addr)],'chunks':list(idautils.Chunks(addr))}
    result['blocks'] = {}
    for addr in (0x064149E0, *ROOTS):
        graph = ida_gdl.FlowChart(ida_funcs.get_func(addr))
        result['blocks'][f'{addr:08X}'] = [[b.start_ea, b.end_ea, [s.start_ea for s in b.succs()]] for b in graph]
    audited_sites = {int(r['site_elf'],16) for r in rows}
    result['instructions'] = {}
    for site in sorted(audited_sites):
        f = ida_funcs.get_func(site)
        context = []
        addr = site
        if f:
            for i in range(14):
                addr = idc.prev_head(addr, f.start_ea)
                if addr == idc.BADADDR:
                    break
                context.append((addr, idc.generate_disasm_line(addr, 0)))
        result['instructions'][f'{site:08X}'] = list(reversed(context))
    (OUT/'ida-walk.json').write_text(json.dumps(result, indent=2), encoding='utf-8')

try:
    main()
finally:
    ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    ida_pro.qexit(0)
