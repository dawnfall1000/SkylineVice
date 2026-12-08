"""Resolve names to addresses. idat args: <out> <name> [<name> ...]   (prints NAME ADDR, 'FFFFFFFFFFFFFFFF' when absent)"""
import ida_auto, ida_loader, ida_pro, idc, ida_name
out=open(idc.ARGV[1],'w'); ida_auto.auto_wait()
for n in idc.ARGV[2:]:
    print(n,'%08X'%ida_name.get_name_ea(0xffffffffffffffff,n),file=out)
out.close(); ida_loader.set_database_flag(ida_loader.DBFL_KILL); ida_pro.qexit(0)
