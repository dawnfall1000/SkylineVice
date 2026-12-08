"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): IDA script (idat): vtable slot dump and global xrefs; template, addresses are hard-coded.
Needs ../scan.py next to it."""
import ida_auto, ida_funcs, ida_loader, ida_pro, idc, ida_bytes, ida_name, idautils
out=open(idc.ARGV[1],'w'); ida_auto.auto_wait()
base=0xA1B79D8
for s in range(0,0x2C0,8):
    v=ida_bytes.get_qword(base+s)
    print('%03X %08X %s'%(s,v,idc.get_func_name(v) or ida_name.get_name(v)),file=out)
for g in (0xE6C4AC0,0xE6C4AC8,0xE55D398):
    print('== xrefs %08X'%g,file=out)
    seen={}
    for x in idautils.XrefsTo(g):
        f=ida_funcs.get_func(x.frm); k=f.start_ea if f else 0
        seen.setdefault(k,[]).append(x.frm)
    for k,v in sorted(seen.items()):
        print('  %08X %s n=%d first=%08X w=%s'%(k,idc.get_func_name(k),len(v),v[0],','.join('%08X'%a for a in v if idc.print_insn_mnem(a)=='mov' and idc.get_operand_type(a,0)==2)[:60]),file=out)
out.close(); ida_loader.set_database_flag(ida_loader.DBFL_KILL); ida_pro.qexit(0)
