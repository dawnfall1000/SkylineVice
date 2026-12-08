import struct,sys,collections,re
import capstone
B=open('D:/SkylineVice/target/ps5-boot-current/retail.exe','rb').read()
S=open('D:/SkylineVice/target/stage/retail.exe','rb').read()
def secs(d):
    pe=struct.unpack_from('<I',d,0x3c)[0]; n=struct.unpack_from('<H',d,pe+6)[0]; o0=pe+24+struct.unpack_from('<H',d,pe+20)[0]
    r=[]
    for i in range(n):
        o=o0+i*40; vs,va,rs,ro=struct.unpack_from('<IIII',d,o+8); r.append((d[o:o+8].rstrip(b'\0').decode(),va,vs,ro,rs))
    return r
bs,ss=secs(B),secs(S)
names={}
for l in open('D:/SkylineVice/IDA-Names-PS5-Retail.md',encoding='utf8',errors='replace'):
    m=re.match(r'\s*\|?\s*`?0x([0-9A-Fa-f]{8})`?\s*\|?\s+`?([A-Za-z_][\w:~]*)',l)
    if m: names[int(m.group(1),16)]=m.group(2)
md=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_64)
def soff(rva):
    for n,va,vs,ro,rs in ss:
        if va<=rva<va+max(vs,rs): return ro+rva-va,n
    return None,None
rows=[]
for n,va,vs,ro,rs in bs:
    sn=[x for x in ss if x[0]==n and x[1]==va]
    if not sn: continue
    so=sn[0][3]; L=min(rs,sn[0][4]); i=0
    a=B[ro:ro+L]; b=S[so:so+L]
    if a==b: continue
    while i<L:
        if a[i]!=b[i]:
            j=i
            while j<L and (a[j]!=b[j] or a[j+1:j+4]!=b[j+1:j+4]): j+=1
            rows.append((va+i,a[i:i+16],b[i:i+16])); i=max(j,i+5)
        else: i+=1
out=open('D:/SkylineVice/target/cutcensus.tsv','w')
cnt=collections.Counter(); ud=collections.Counter()
for rva,orig,new in rows:
    elf=rva-0x10000
    ins=next(md.disasm(orig,elf),None)
    kind='other'; tgt=0
    if ins is not None:
        if ins.mnemonic=='call' and orig[0]==0xe8: kind='call'; tgt=int(ins.op_str,16)
        elif 'rip' in ins.op_str:
            kind='ripload'; m=re.search(r'rip ([+-]) 0x([0-9a-f]+)',ins.op_str); 
            if m: tgt=elf+ins.size+(int(m.group(2),16) if m.group(1)=='+' else -int(m.group(2),16))
        elif ins.mnemonic=='push' and ins.op_str=='rbp': kind='prologue'
    trap=''
    if new[0]==0xe9:
        t=rva+5+struct.unpack_from('<i',new,1)[0]; o,sn_=soff(t)
        if o: 
            body=S[o:o+0x180]
            # scan thunk until first jmp back beyond; crude: look for ud2 within 0x60
            trap='ud2' if b'\x0f\x0b' in body[:0x60] else ''
    nm=names.get(tgt,'')
    cnt[(kind,tgt,nm)]+=1
    if trap: ud[(kind,tgt,nm)]+=1
    out.write('%08X\t%s\t%08X\t%s\t%s\t%s\n'%(elf,kind,tgt,nm,trap,ins.mnemonic+' '+ins.op_str if ins else '?'))
out.close()
print('patched sites',len(rows),'with ud2-near',sum(ud.values()))
print('by kind',collections.Counter(k for (k,t,n),c in cnt.items() for _ in range(c)))
print('--- top call targets (callsite arms): count / ud2')
for (k,t,n),c in sorted(cnt.items(),key=lambda x:-x[1]):
    if k=='call' and c>=4: print('%4d %4d %08X %s'%(c,ud[(k,t,n)],t,n))
print('--- top global loads (fences)')
for (k,t,n),c in sorted(cnt.items(),key=lambda x:-x[1]):
    if k=='ripload' and c>=4: print('%4d %4d %08X %s'%(c,ud[(k,t,n)],t,n))
