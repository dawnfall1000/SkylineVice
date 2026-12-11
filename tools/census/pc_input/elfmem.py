import struct,collections
class Elf:
    def __init__(s,path):
        s.d=d=open(path,'rb').read()
        phoff,=struct.unpack_from('<Q',d,0x20); phnum,=struct.unpack_from('<H',d,0x38)
        s.ph=[struct.unpack_from('<IIQQQQQQ',d,phoff+i*56) for i in range(phnum)]
        dyn=[p for p in s.ph if p[0]==2][0]
        t={}
        for i in range(dyn[5]//16):
            k,v=struct.unpack_from('<QQ',d,dyn[2]+i*16); t.setdefault(k,v)
        s.rel={}
        o=s.off(t[7])
        for i in range(t[8]//24):
            off,info,add=struct.unpack_from('<QQq',d,o+i*24)
            if info&0xffffffff==8: s.rel[off]=add
    def off(s,va):
        for p in s.ph:
            if p[0]==1 and p[3]<=va<p[3]+p[5]: return va-p[3]+p[2]
        raise KeyError(hex(va))
    def rd(s, va, n):
        o=s.off(va); return s.d[o:o+n]
    def q(s,va): return s.rel.get(va, struct.unpack('<Q',s.rd(va,8))[0])
    def u32(s,va): return struct.unpack('<I',s.rd(va,4))[0]
    def cstr(s,va):
        o=s.off(va); e=s.d.index(b'\0',o); return s.d[o:e].decode('latin1')
