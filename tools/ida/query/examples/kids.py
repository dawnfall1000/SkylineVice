"""One-off investigation helper (template, layout and addresses of the retail ELF at round r77): Process reader: loader children list of a running Kyty process. usage: kids.py <pid> <hex loader address>.
Needs ../scan.py next to it."""
import os
import subprocess, sys, struct
pid=sys.argv[1]; loader=int(sys.argv[2],16)
def rd(a,n):
    out=subprocess.check_output([sys.executable,os.path.join(os.path.dirname(os.path.abspath(__file__)),'..','scan.py'),pid,'dump',f'{a:X}',str(n)],text=True)
    qs=[]
    for l in out.splitlines():
        qs+= [int(x,16) for x in l.split()[1:]]
    return qs
L=rd(loader,0x50)
print('loader vt %X state %d'%(L[0]-0x900000000, L[2]&0xffffffff), ['%X'%q for q in L])
ptr=L[4]; n=L[5]&0xffff
print('children',n,'at %X'%ptr, ' second list %X n=%d'%(L[6], L[7]&0xffff))
kids=rd(ptr,8*n)
from collections import Counter
c=Counter()
for i,k in enumerate(kids):
    if not k: print(i,'null'); continue
    d=rd(k,0x60)
    vt=d[0]-0x900000000; st=d[2]&0xffffffff; sub=d[2]>>32
    c[(vt,st)]+=1
    print(i,'%X'%k,'vt %X state %d sub %d'%(vt,st,sub), ' '.join('%X'%q for q in d[1:12]))
print(c)
