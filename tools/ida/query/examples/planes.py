"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): Process reader: entry plane table of a running Kyty process. usage: planes.py <pid>.
Needs ../scan.py next to it."""
import os
import subprocess, sys, struct
pid=sys.argv[1]
def rdb(a,n):
    out=subprocess.check_output([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','scan.py'),pid,'dump',f'{a:X}',str((n+15)//16*16)],text=True)
    b=b''
    for l in out.splitlines():
        for x in l.split()[1:]: b+=struct.pack('<Q',int(x,16))
    return b
B=0x900000000
e=rdb(B+0xCD2B490,0x948)
u8=lambda o:e[o]; u32=lambda o:struct.unpack_from('<I',e,o)[0]; u64=lambda o:struct.unpack_from('<Q',e,o)[0]
print('entry hash %08X obj %X'%(u32(0x4C8),u64(8)))
print('+1520 %X  +1528 %d +1529 %d +1530 %d +1539 %d +1540 %d  +2228 %d +2230 %d +2288 %d  +1548 count %d  +2216 %X +2360 %X'%(u64(1520),u8(1528),u8(1529),u8(1530),u8(1539),u8(1540),u8(2228),u8(2230),u8(2288),u32(1548),u64(2216),u64(2360)))
idx=[u32(1552+4*i) for i in range(min(u32(1548),24))]
print('plane idx',idx)
print('+1440 handle %08X  +1408.. %s  +1532 %d'%(u32(1440),[hex(u32(1408+8*i)) for i in range(4)],struct.unpack_from('<i',e,1532)[0]))
for name,cell in (('CD2AC20',0xCD2AC20),('CD2AC30',0xCD2AC30)):
    t=rdb(B+cell,16); ptr,cnt,cap=struct.unpack_from('<QHH',t,0)
    print(name,'ptr %X count %d cap %d'%(ptr,cnt,cap))
    if ptr and cnt:
        r=rdb(ptr,48*cnt)
        for i in range(cnt):
            w,h,size,al,a4,kind,asyn,st=struct.unpack_from('<IIIIHBBB',r,48*i)
            back,handle=struct.unpack_from('<QI',r,48*i+32)
            print('  %2d %dx%d size %X align %X a4 %04X kind %d async %d state %d backing %X handle %08X'%(i,w,h,size,al,a4,kind,asyn,st,back,handle))
