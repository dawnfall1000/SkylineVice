from capstone import *
from capstone.x86 import *
import csv,re,json,struct
e=open('D:/SkylineVice/_decomp/ps5-retail/eboot.elf','rb').read()
phoff=struct.unpack_from('<Q',e,0x20)[0]
SEGS=[]
for i in range(struct.unpack_from('<H',e,0x38)[0]):
    t,f,off,va,pa,fsz,msz,al=struct.unpack_from('<IIQQQQQQ',e,phoff+56*i)
    if t==1: SEGS.append((va,off,fsz))
def rd(va,n):
    for sva,off,fsz in SEGS:
        if sva<=va<sva+fsz: return e[off+va-sva:off+va-sva+n]
    return b''
cs=Cs(CS_ARCH_X86,CS_MODE_64);cs.detail=True
names={}
for l in open('D:/SkylineVice/IDA-Names-PS5-Retail.md'):
    m=re.match(r'0x([0-9A-Fa-f]{8})\s+(\S+)',l)
    if m: names[int(m[1],16)]=m[2]
def body(s,n=0x600):
    out=[]
    for i in cs.disasm(rd(s,n),s):
        out.append(i)
        if i.mnemonic in('ret',) and len(out)>3: break
    return out
def strings(code):
    res=[]
    for i in code:
        if i.mnemonic=='lea' and i.operands[1].type==X86_OP_MEM and i.operands[1].mem.base==X86_REG_RIP:
            a=i.address+i.size+i.operands[1].mem.disp
            b=rd(a,64)
            m=re.match(rb'[ -~]{5,60}',b)
            if m: res.append(m[0].decode())
    return res
rows=list(csv.DictReader(open('D:/SkylineVice/target/wk-r52-u7/rows.tsv'),delimiter='\t'))
out={}
seen=set()
for r in rows:
    t=int(r['true_row'])
    if not 181<=t<=220 or r['callback'] in seen: continue
    cb=int(r['callback'],16)
    seen.add(r['callback'])
    code=body(cb)
    calls=[i.operands[0].imm for i in code if i.mnemonic in('call','jmp') and i.operands[0].type==X86_OP_IMM]
    body_fn=[c for c in calls if c>0x2000 and c<0x8f67000]
    # second level
    tgt=body_fn[0] if body_fn else None
    strs=[];callee=[]
    if tgt:
        c2=body(tgt,0x2000)
        strs=strings(c2)[:6]
        callee=[(f'{i.operands[0].imm:08X}',names.get(i.operands[0].imm,'')) for i in c2 if i.mnemonic=='call' and i.operands[0].type==X86_OP_IMM and i.operands[0].imm>0x2000][:10]
    out[t]=dict(cb=r['callback'],body=f'{tgt:08X}' if tgt else None,body_name=names.get(tgt,'') if tgt else '',strings=strs+strings(code)[:3],callees=callee)
    print(t,r['callback'],names.get(cb,''),out[t]['body'],out[t]['body_name'],out[t]['strings'],[c[1] or c[0] for c in callee][:6])
json.dump(out,open('D:/SkylineVice/target/wk-r52-u7/roles.json','w'),indent=1)
