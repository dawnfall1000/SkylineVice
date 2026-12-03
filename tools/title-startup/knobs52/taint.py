import sys,json,collections
sys.path.insert(0,'.')
from elf import *
from capstone import x86_const as X
CS=json.load(open('cellsites.json'))
GET=0x1D2B6B0
VOL={'rax','rcx','rdx','rsi','rdi','r8','r9','r10','r11'}
ARGS=['rdi','rsi','rdx','rcx','r8','r9']
reads=collections.defaultdict(set)  # abs offset -> set((insn, mnem+ops, root))
icache={}
def dec(a):
    r=icache.get(a)
    if r is None:
        r=icache[a]=list(md.disasm(rd(a,15),a,1))
    return r
def walk(start,taint,root,depth,limit=0x500,seen_funcs=None):
    work=[(start,dict(taint))]; seen=set(); n=0
    while work:
        a,t=work.pop()
        while True:
            key=(a,tuple(sorted(t.items())))
            if key in seen or a-start>limit or a<start-0x100: break
            seen.add(key); n+=1
            if n>4000: return
            d=dec(a)
            if not d: break
            i=d[0]; m=i.mnemonic; ops=i.operands; nt=dict(t); R=i.reg_name
            for o in ops:
                if o.type==X.X86_OP_MEM and o.mem.base and R(o.mem.base) in t and t[R(o.mem.base)]>=0:
                    reads[t[R(o.mem.base)]+o.mem.disp].add((a,m+' '+i.op_str,root))
            if m=='mov' and len(ops)==2 and ops[0].type==X.X86_OP_REG:
                dst=R(ops[0].reg); s=ops[1]; nt.pop(dst,None)
                if s.type==X.X86_OP_REG and R(s.reg) in t: nt[dst]=t[R(s.reg)]
                elif s.type==X.X86_OP_MEM and s.mem.base and R(s.mem.base) in t and t[R(s.mem.base)]==-1 and s.mem.disp==8 and not s.mem.index: nt[dst]=0
            elif m=='lea' and ops[1].mem.base and R(ops[1].mem.base) in t and t[R(ops[1].mem.base)]>=0 and not ops[1].mem.index:
                nt[R(ops[0].reg)]=t[R(ops[1].mem.base)]+ops[1].mem.disp
            elif m=='add' and ops[0].type==X.X86_OP_REG and R(ops[0].reg) in t and ops[1].type==X.X86_OP_IMM and t[R(ops[0].reg)]>=0:
                nt[R(ops[0].reg)]=t[R(ops[0].reg)]+ops[1].imm
            elif m=='call':
                tgt=ops[0].imm if ops[0].type==X.X86_OP_IMM else None
                if tgt==GET and 'rdi' in t and t['rdi']>=0: nt={r:v for r,v in nt.items() if r not in VOL}; nt['rax']=t['rdi']+0x808
                elif tgt is None and 'rdi' in t and t['rdi']==0 and ops[0].type==X.X86_OP_REG: nt={r:v for r,v in nt.items() if r not in VOL}; nt['rax']=0x808
                else:
                    if tgt and depth>0:
                        sub={r:t[r] for r in ARGS if r in t and t[r]>=0}
                        if sub: walk(tgt,sub,root,depth-1,limit,seen_funcs)
                    nt={r:v for r,v in nt.items() if r not in VOL}
            elif ops and ops[0].type==X.X86_OP_REG and m not in('test','cmp','push','jmp','ret') and not m.startswith('j'):
                nt.pop(R(ops[0].reg),None)
            t=nt
            if m=='ret': break
            if m=='jmp':
                if ops[0].type!=X.X86_OP_IMM: break
                a=ops[0].imm; continue
            if m.startswith('j') and ops[0].type==X.X86_OP_IMM: work.append((ops[0].imm,dict(t)))
            a+=i.size
# cell sites: dst reg gets -1
for a,s in CS['cell']:
    d=dec(a)[0]
    if d.mnemonic!='mov' or d.operands[0].type!=X.X86_OP_REG: continue
    walk(a+d.size,{d.reg_name(d.operands[0].reg):-1},hex(a),3,0x2400)
# getter lea/call sites: lea rdx,[rip+getter] — taint rax? skip; call sites handled via cell chain
json.dump({hex(k):sorted((hex(a),s,r) for a,s,r in v) for k,v in reads.items()},open('reads.json','w'))
print(len(reads))
