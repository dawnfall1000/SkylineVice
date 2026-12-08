"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): Process reader: streaming bank node pool of a running Kyty process. usage: nodes.py <pid> <hex bank global elf va> [all].
Needs ../scan.py next to it."""
import os
import subprocess, sys, struct
pid=sys.argv[1]; bank_elf=int(sys.argv[2],16)
def rdb(a,n):
    out=subprocess.check_output([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','scan.py'),pid,'dump',f'{a:X}',str((n+15)//16*16)],text=True)
    b=b''
    for l in out.splitlines():
        for x in l.split()[1:]: b+=struct.pack('<Q',int(x,16))
    return b
B=0x900000000
bank=struct.unpack('<Q',rdb(B+bank_elf,8)[:8])[0]
print('bank %X'%bank)
pool=rdb(bank+0x18,0x90)
base,stride,cap=struct.unpack_from('<QII',pool,0)
count=struct.unpack_from('<I',pool,0x74)[0]; lst=struct.unpack_from('<Q',pool,0x78)[0]; q80=struct.unpack_from('<Q',pool,0x80)[0]
print('pool base %X stride %X cap %d  list count %d list %X q80 %X'%(base,stride,cap,count,lst,q80))
raw=rdb(base,stride*cap)
from collections import Counter
c=Counter()
for i in range(cap):
    n=raw[i*stride:(i+1)*stride]
    sid=struct.unpack_from('<I',n,0)[0]; st=n[0xa0]
    c[st]+=1
    if 0x2EE5<=(sid&0xFFFFFFF)<=0x2EF1 or (st not in (0,) and len(sys.argv)>3):
        rows=[struct.unpack_from('<QQQ',n,0x18+k*0x18) for k in range(4)]
        print('slot %d id %08X state %d b8 %d b9 %d w0a %04X q10 %X order %d rows %s'%(i,sid,st,n[8],n[9],struct.unpack_from('<H',n,0xa)[0],struct.unpack_from('<Q',n,0x10)[0],struct.unpack_from('<Q',n,0x98)[0],' '.join('(%X,%X,%X)'%r for r in rows)))
        print('   raw', n.hex())
print('states',c)
