"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): IDA script (idat): xref census of the AMPR base and buddy table; addresses are for the retail ELF.
Needs ../scan.py next to it."""
import ida_auto, ida_funcs, ida_loader, ida_pro, idautils, idc, ida_nalt, ida_bytes, collections
out=open(idc.ARGV[1],'w',encoding='utf-8')
ida_auto.auto_wait()
assert bytes(ida_nalt.retrieve_input_file_sha256()).hex().startswith('8864ed04')
BASE=0xE546058; TABLE=[0xE0EF0D0,0xE0EF0D8,0xE0EF0DC,0xE0EF0E0,0xE0EF0E4,0xE0EF280]
def funcs(ea):
    s=collections.Counter()
    for x in idautils.XrefsTo(ea):
        f=ida_funcs.get_func(x.frm); s[f.start_ea if f else 0]+=1
    return s
b=funcs(BASE); t=collections.Counter()
for a in TABLE:
    for k,v in funcs(a).items(): t[k]+=v
print('base xref sites',sum(b.values()),'functions',len(b),file=out)
both=[f for f in b if f in t]
print('functions using base AND the buddy table',len(both),file=out)
for f in sorted(both): print('  %08X %s base=%d table=%d'%(f,idc.get_func_name(f),b[f],t[f]),file=out)
print('table-only functions',len([f for f in t if f not in b]),file=out)
for f in sorted(f for f in t if f not in b): print('  %08X %s table=%d'%(f,idc.get_func_name(f),t[f]),file=out)
# pattern census: instruction following the base load
pat=collections.Counter()
for x in idautils.XrefsTo(BASE):
    m=idc.print_insn_mnem(x.frm); pat[m]+=1
print('mnemonics at base refs',dict(pat),file=out)
out.close(); ida_loader.set_database_flag(ida_loader.DBFL_KILL); ida_pro.qexit(0)
