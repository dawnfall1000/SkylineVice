import re,sys,mmap
f=open(sys.argv[1],'rb'); m=mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ)
out=open(sys.argv[2],'w',encoding='utf8')
for x in re.finditer(rb'[\x20-\x7e]{4,}',m):
    out.write('%08X\t%s\n'%(x.start(),x.group().decode()))
for x in re.finditer(rb'(?:[\x20-\x7e]\x00){5,}',m):
    out.write('%08X\tW:%s\n'%(x.start(),x.group().decode('utf-16le')))
