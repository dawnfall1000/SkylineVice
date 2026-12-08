"""Direct code callers of functions. idat args: <out> <hex function ea> [<hex function ea> ...]
One line per function: ea name <- count: caller(name), ... (first 14)."""
import ida_auto, ida_loader, ida_pro, idautils, idc
out=open(idc.ARGV[1],'w',encoding='utf-8'); ida_auto.auto_wait()
for a in idc.ARGV[2:]:
    f=int(a,16)
    xs=list(idautils.CodeRefsTo(f,0))
    print('%08X %s <- %d: %s'%(f,idc.get_func_name(f),len(xs),', '.join('%08X(%s)'%(x,idc.get_func_name(x)[:30]) for x in xs[:14])),file=out)
out.close(); ida_loader.set_database_flag(ida_loader.DBFL_KILL); ida_pro.qexit(0)
