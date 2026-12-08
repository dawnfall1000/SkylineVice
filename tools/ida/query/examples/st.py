"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): IDA script (idat): xrefs of three globals plus vtable names; template, addresses are hard-coded.
Needs ../scan.py next to it."""
import ida_auto, ida_funcs, ida_loader, ida_pro, idc, ida_name, idautils, ida_bytes
out=open(idc.ARGV[1],'w'); ida_auto.auto_wait()
for a in (0xE799630,0xE7926F0,0xE792598):
    print('%08X name=%s'%(a,ida_name.get_name(a)),file=out)
    n=0
    for x in idautils.XrefsTo(a):
        f=ida_funcs.get_func(x.frm)
        print('   %08X %s'%(x.frm, idc.get_func_name(x.frm)),file=out); n+=1
        if n>6: break
f=ida_funcs.get_func(0xCD62E8)
print('fn %08X..%08X %s'%(f.start_ea,f.end_ea,idc.get_func_name(f.start_ea)),file=out)
# all store-vtable strings: scan for other stores with same vtable family? print names of vtables
for v in (0xA2B8EC8,0xA2CE138,0xA2B8B48):
    print('vt %08X %s'%(v,ida_name.get_name(v)),file=out)
out.close(); ida_loader.set_database_flag(ida_loader.DBFL_KILL); ida_pro.qexit(0)
