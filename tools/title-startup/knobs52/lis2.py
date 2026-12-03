import sys,csv,json
sys.path.insert(0,'.')
from elf import *
rows=list(csv.DictReader(open('D:/SkylineVice/target/census/quality-knobs-overlay.tsv'),delimiter='\t'))
KC={};KS={}
for r in rows:
    if r['storage'].startswith('collection+'):
        o=int(r['storage'].split('+')[1],16); KC[o]=(r['key'],r['live_class']); KS[0x410+o]=(r['key'],r['live_class'])
LIS=[int(x,16) for x in '2230c40 397b960 5347c60 2bae030 3e5b410 526d6c0 2badde0 3e773b0 523ee30 53481a0 2bae3e0 273b1c0 2204c90 2bae7d0 3d19df0 51c7a60 64b05e0 5e20430 33065e0 608f250 4023420 59f0220 62bb9a0 2bae460 8c9deb0 53233a0 53233b0 6033250 52b7980 2bae3d0 2bae360'.split()]
def scan(a,lim=0x700,tab=None):
    x=a;out=[];int3=0
    while x<a+lim:
        d=list(md.disasm(rd(x,15),x,1))
        if not d: break
        d=d[0]
        if d.mnemonic=='int3':
            int3+=1
            if int3>=2: break
        else: int3=0
        for o in d.operands:
            if o.type==3 and o.mem.base and d.reg_name(o.mem.base) in('rdi','rsi','rdx','rcx','r8','r14','r15','rbx','r12','r13') and not o.mem.index:
                for tag,K in(('C',KC),('S',KS)):
                    if o.mem.disp in K and not(tag=='C' and o.mem.disp<0x20): out.append((x,K[o.mem.disp][0],K[o.mem.disp][1][:4],d.reg_name(o.mem.base),tag))
        x+=d.size
    return x-a,out
if __name__=='__main__':
    for a in LIS:
        n,o=scan(a)
        by={}
        for x,k,c,b,t in o: by.setdefault((k,c,t),set()).add(b)
        print(hex(a),hex(n),[(k.split('.',1)[1]+('*' if c=='unre' else '')+t,sorted(b)[:2]) for (k,c,t),b in by.items()][:16])
