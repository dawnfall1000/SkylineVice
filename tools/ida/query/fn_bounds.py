"""Function bounds and names. idat args: <out> <hex ea> [<hex ea> ...]"""
import ida_auto, ida_funcs, ida_loader, ida_pro, idc
out=open(idc.ARGV[1],'w'); ida_auto.auto_wait()
for a in idc.ARGV[2:]:
    ea=int(a,16); f=ida_funcs.get_func(ea)
    print(a, ('%08X..%08X %s'%(f.start_ea,f.end_ea,idc.get_func_name(ea))) if f else 'nofunc', file=out)
out.close(); ida_loader.set_database_flag(ida_loader.DBFL_KILL); ida_pro.qexit(0)
