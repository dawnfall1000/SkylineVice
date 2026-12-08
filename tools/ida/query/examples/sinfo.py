"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): Process reader: streaming info entries by index. usage: sinfo.py <pid> <hex idx> [...].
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
owner=struct.unpack('<Q',rdb(B+0xE5565A8,8)[:8])[0]
hdr=rdb(owner,32); n20=struct.unpack_from('<I',hdr,20)[0]
print('owner %X [+20]=%d'%(owner,n20))
loaded_ptr=struct.unpack('<Q',rdb(owner+92240,8)[:8])[0]
for idx in [int(x,16) for x in sys.argv[2:]]:
    b=idx%503
    base=owner+16*n20+32+160*b
    h=rdb(base,16); cnt=struct.unpack_from('<I',h,4)[0]; ptr=struct.unpack_from('<Q',h,8)[0]
    ents=rdb(ptr,28*cnt) if cnt else b''
    lb=struct.unpack('<I',rdb(loaded_ptr+4*(idx>>5),4)[:4])[0]
    for i in range(cnt):
        e=ents[28*i:28*i+28]
        d0,d1=struct.unpack_from('<II',e,0)
        if (d0&0xFFFFFFF)==idx:
            w16,w18=struct.unpack_from('<HH',e,16); b20,b21,b22,b23,b24,b25=struct.unpack_from('<6B',e,20); w26=struct.unpack_from('<H',e,26)[0]
            print('idx %X: d0 %08X next %08X virt %d phys %d mod %d b23 %d flags24 %02X flags25 %02X w26 %04X state %d  loadedbit %d  raw %s'%(idx,d0,d1,w16,w18,b22,b23,b24,b25,w26,(w26>>5)&0xF,(lb>>(idx&31))&1,e.hex()))
