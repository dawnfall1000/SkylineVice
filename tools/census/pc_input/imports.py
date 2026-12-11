import struct,sys,collections
d=open(sys.argv[1],'rb').read()
phoff,=struct.unpack_from('<Q',d,0x20); phnum,=struct.unpack_from('<H',d,0x38)
ph=[struct.unpack_from('<IIQQQQQQ',d,phoff+i*56) for i in range(phnum)]
dyn=[p for p in ph if p[0]==2][0]
# dynlibdata: the flagless LOAD
dl=[p for p in ph if p[0]==1 and p[1]==0][0]
base=dl[2]
tags=collections.defaultdict(list)
for i in range(dyn[5]//16):
    t,v=struct.unpack_from('<QQ',d,dyn[2]+i*16); tags[t].append(v)
def one(t): return tags[t][0]
va2off=lambda va: next(va-p[3]+p[2] for p in ph if p[0]==1 and p[3]<=va<p[3]+p[5])
strtab=va2off(one(5)); symtab=va2off(one(6)); symsz=one(0x6100003f)
jmprel=va2off(one(0x17)); pltsz=one(2); rela=va2off(one(7)); relasz=one(8)
def s(o):
    e=d.index(b'\0',strtab+o); return d[strtab+o:e].decode()
B='ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-'
def dec(x):
    v=0
    for c in x: v=v*64+B.index(c)
    return v
libs={}; mods={}
for v in tags[0x61000049]: libs[(v>>48)&0xffff]=s(v&0xffffffff)
for v in tags[0x61000045]: mods[(v>>48)&0xffff]=s(v&0xffffffff)
syms=[]
for i in range(symsz//24):
    n,info,oth,shn,val,sz=struct.unpack_from('<IBBHQQ',d,symtab+i*24)
    syms.append((s(n),val))
out=open(sys.argv[2],'w')
def emit(kind,tab,sz):
    for i in range(sz//24):
        off,info,add=struct.unpack_from('<QQq',d,tab+i*24)
        si=info>>32
        if not si: continue
        nm=syms[si][0]
        p=nm.split('#')
        if len(p)==3: out.write('%s\t%08X\t%s\t%s\t%s\n'%(kind,off,p[0],libs.get(dec(p[1]),'?'),mods.get(dec(p[2]),'?')))
emit('plt',jmprel,pltsz); emit('rela',rela,relasz)
print(libs); print(len(syms))
