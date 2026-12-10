import sys,numpy as np,bisect
d=np.fromfile(sys.argv[1],dtype=np.uint8)[0x4000:0x4000+0x8f692dc]
lo,hi=int(sys.argv[2],16),int(sys.argv[3],16)
n=len(d)-4
disp=(d[:n].astype(np.int64)|(d[1:n+1].astype(np.int64)<<8)|(d[2:n+2].astype(np.int64)<<16)|(d[3:n+3].astype(np.int64)<<24))
disp=np.where(disp>=1<<31,disp-(1<<32),disp)
pos=np.arange(n,dtype=np.int64)
# function starts from pseudoc dir listing
import os
starts=[]
for a in os.listdir('target/pseudoc'):
    p='target/pseudoc/'+a
    if os.path.isdir(p): starts+= [int(f[:8],16) for f in os.listdir(p) if f.endswith('.c')]
starts.sort()
for imm in (0,1,4):
    t=pos+4+imm+disp
    for i in np.nonzero((t>=lo)&(t<hi))[0]:
        j=bisect.bisect_right(starts,int(i))-1
        print('%08X imm%d -> %08X  fn~%08X'%(i,imm,t[i],starts[j] if j>=0 else 0))
