import csv,collections,re,json,struct
import capstone as cs
exec(open('dis.py').read().split('md=')[0])
md=cs.Cs(cs.CS_ARCH_X86,cs.CS_MODE_64)
W='D:/SkylineVice/target/wk-r39-f3/'
sites={}
for rt in ('064ADF50','0650C910','0643D700','05B98F70'):
    for r in csv.DictReader(open(W+f'walk_{rt}.tsv'),delimiter='\t'):
        if r['row']=='frontier':
            sites.setdefault((r['site'],r['target_or_kind'],r['detail'].strip()),set()).add(rt)
def u32(a):
    b=rd(a,4);return struct.unpack('<I',b)[0] if b else None
res=[];cnt=collections.Counter();slots=collections.Counter()
for (s,k,det),rts in sorted(sites.items()):
    a=int(s,16)
    ins=list(md.disasm(rd(a-0x28,0x28),a-0x28))
    # drop trailing partial/desync: keep those ending exactly at a
    ins=[i for i in ins if i.address+i.size<=a]
    pre=[f'{i.mnemonic} {i.op_str}' for i in ins]
    last=pre[-6:]
    cur=list(md.disasm(rd(a,8),a))[0]
    cls='unclassified';note=''
    low=' | '.join(last)
    if k=='indirect-jmp' and re.search(r'movsxd.*\+ .*\*4\]',low) and re.search(r'add \w+, \w+',low):
        cls='switch-jump-table';note='in-function relative table'
    elif det=='qword ptr [rax]' and ('edx, 0x10' in low or 'esi, 0x' in low and 'edx, 0x10' in low):
        cls='cpu-allocator-vcall';note='[obj]->alloc(size,align16); TLS/heap allocator'
    elif det=='qword ptr [rax + 0x30]' and (True):
        nxt=list(md.disasm(rd(a,16),a))
        cls='allocator-fail-vcall' if len(nxt)>1 and nxt[1].mnemonic=='int' else 'vcall+0x30'
    elif det.startswith('qword ptr [rip'):
        cls='bss-hook-or-got'
    elif det in('rax','rcx','rdx','rdi','r11','r8','r9') and k=='indirect-jmp' and 'qword ptr [rip' in low:
        cls='plt-or-import-tail'
    elif det.startswith('qword ptr [r') or det.startswith('qword ptr [rbp'):
        m=re.search(r'\+ (0x[0-9a-f]+)\]',det)
        cls='vcall'; note=m.group(1) if m else '0'
        slots[note]+=1
    elif det in('rax','rcx','rdx','rdi','rsi','rbx','r8','r9','r11'):
        cls='register-call/jmp'
    cnt[cls]+=1
    res.append(dict(site=s,kind=k,detail=det,cls=cls,note=note,roots=sorted(rts),ctx=low[-160:]))
print(cnt);print(slots.most_common(25))
json.dump(res,open('frontiers2.json','w'),indent=0)
for r in res:
    if r['cls'] in('unclassified','register-call/jmp','plt-or-import-tail','bss-hook-or-got'):print(r['site'],r['kind'],r['detail'],r['cls'],'|',r['ctx'])
