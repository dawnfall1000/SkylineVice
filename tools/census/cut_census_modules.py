import struct,re,collections,subprocess,os
S=open('D:/SkylineVice/target/stage/retail.exe','rb').read()
B=open('D:/SkylineVice/target/ps5-boot-current/retail.exe','rb').read()
def secs(d):
    pe=struct.unpack_from('<I',d,0x3c)[0]; n=struct.unpack_from('<H',d,pe+6)[0]; opt=pe+24; o0=opt+struct.unpack_from('<H',d,pe+20)[0]
    return [(struct.unpack_from('<IIII',d,o0+i*40+8)) for i in range(n)],opt
ss,opt=secs(S)
def off(rva):
    for vs,va,rs,ro in ss:
        if va<=rva<va+max(vs,rs): return ro+rva-va
imp=struct.unpack_from('<I',S,opt+112+8)[0]; names={}; io=off(imp)
while True:
    ilt,_,_,nm,iat=struct.unpack_from('<IIIII',S,io)
    if not nm: break
    k=0; lo=off(ilt or iat)
    while True:
        v=struct.unpack_from('<Q',S,lo+8*k)[0]
        if not v: break
        if not v>>63:
            no=off(v&0x7fffffff); names[iat+8*k]=S[no+2:S.index(b'\0',no+2)].decode()
        k+=1
    io+=20
# export -> rust file
exp2file={}
for root,_,fs in os.walk('D:/SkylineVice/crates'):
    for f in fs:
        if f.endswith('.rs'):
            p=os.path.join(root,f)
            for m in re.finditer(r'(?:fn|static)\s+(skylinevice_\w+)',open(p,encoding='utf8',errors='replace').read()):
                exp2file.setdefault(m.group(1),os.path.relpath(p,'D:/SkylineVice/crates').replace('\\','/'))
mod=collections.defaultdict(lambda: collections.Counter())
for l in open('D:/SkylineVice/target/cutcensus.tsv'):
    elf,kind,tgt,nm,trap,ins=l.rstrip('\n').split('\t')
    rva=int(elf,16)+0x10000; o=off(rva)
    owner='(no import in thunk)'
    if S[o]==0xe9:
        t=rva+5+struct.unpack_from('<i',S,o+1)[0]; to=off(t)
        if to:
            body=S[to:to+0x100]
            for i in range(len(body)-6):
                if body[i:i+2]==b'\xff\x15' or (body[i] in (0x48,0x4c) and body[i+1]==0x8b and body[i+2]&0xc7==5):
                    w=2 if body[i]==0xff else 3
                    tr=t+i+w+4+struct.unpack_from('<i',body,i+w)[0]
                    if tr in names: owner=exp2file.get(names[tr],names[tr]); break
    mod[owner][kind]+=1
    if trap: mod[owner]['ud2']+=1
rows=sorted(mod.items(),key=lambda x:-sum(v for k,v in x[1].items() if k!='ud2'))
out=open('D:/SkylineVice/target/cutcensus-modules.tsv','w')
for o,c in rows:
    tot=sum(v for k,v in c.items() if k!='ud2')
    out.write('%d\t%d\t%d\t%d\t%d\t%s\n'%(tot,c['call'],c['ripload'],c['other']+c['prologue'],c['ud2'],o))
print(len(rows)); 
for o,c in rows[:45]:
    tot=sum(v for k,v in c.items() if k!='ud2'); print('%5d call %4d load %4d other %4d ud2 %4d  %s'%(tot,c['call'],c['ripload'],c['other']+c['prologue'],c['ud2'],o))
