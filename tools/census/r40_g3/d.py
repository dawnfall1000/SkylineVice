import sys
sys.path.insert(0,r'D:/SkylineVice-wt/r40-g3/tools/census/r40_g3')
from xref import *
a=int(sys.argv[1],16);n=int(sys.argv[2],16)
va=a
end=a+n
while va<end:
    ins=dis(va,15)
    if not ins: print('%08X ??'%va);va+=1;continue
    i=ins[0];print('%08X %s %s'%(i.address,i.mnemonic,i.op_str));va+=i.size
