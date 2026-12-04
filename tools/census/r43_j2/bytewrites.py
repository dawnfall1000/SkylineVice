import sys, struct
from elfdis import b, segs, dis
target=int(sys.argv[1],16)
out=[]
for va,off,fs in segs:
    seg=b[off:off+fs]
    for pat,extra in [(b'\xc6\x05',5),]:
        i=seg.find(pat)
        while i>=0:
            d=struct.unpack_from('<i',seg,i+2)[0]
            if va+i+2+4+1+d==target: out.append(va+i)
            i=seg.find(pat,i+1)
    for m in (0x05,0x0d,0x15,0x1d,0x25,0x2d,0x35,0x3d):
        pat=bytes([0x88,m]); i=seg.find(pat)
        while i>=0:
            d=struct.unpack_from('<i',seg,i+2)[0]
            if va+i+6+d==target: out.append(va+i)
            i=seg.find(pat,i+1)
for a in out: print(hex(a))
