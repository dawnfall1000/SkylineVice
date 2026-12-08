"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): Process reader: movie entry table of a running Kyty process. usage: movies.py <pid> [dump].
Needs ../scan.py next to it."""
import os
import subprocess, sys
pid=sys.argv[1]
def rd(a,n):
    out=subprocess.check_output([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','scan.py'),pid,'dump',f'{a:X}',str(n)],text=True)
    qs=[]
    for l in out.splitlines(): qs+= [int(x,16) for x in l.split()[1:]]
    return qs
B=0x900000000
n=rd(B+0xCD4CEE0,8)[0]&0xffffffff
print('entries',n)
for i in range(n):
    e=B+0xCD2B490+i*0x948
    q=rd(e,0x948)
    h=q[0x4C8//8]&0xffffffff
    obj=q[1]
    b1300=(q[1300//8]>>((1300%8)*8))&0xff; b1530=(q[1530//8]>>((1530%8)*8))&0xff; b2230=(q[2230//8]>>((2230%8)*8))&0xff
    st=None
    if obj:
        o=rd(obj,0x200); st=(o[452//8]>>((452%8)*8))&0xff
    print(i,'hash %08X obj %X state %s b1300=%d b1530=%d b2230=%d q0=%X'%(h,obj,st,b1300,b1530,b2230,q[0]))
    if obj and len(sys.argv)>2:
        for k in range(0,0x200,16): print('   +%03X %016X %016X'%(k,o[k//8],o[k//8+1]))
for name,base,cnt in (('BF14738',0xBF14738,0xBF14734),('BF15940',0xBF15940,0xBF1593C)):
    c=rd(B+cnt,8)[0]&0xffffffff
    print(name,'count',c)
    for i in range(min(c,40)):
        q=rd(B+base+i*72,72)
        print('  ',i,'hash %08X'%(q[0]&0xffffffff),' '.join('%016X'%x for x in q))
