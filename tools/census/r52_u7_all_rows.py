import sys
sys.argv=['x','D:/SkylineVice/_decomp/ps5-retail/eboot.elf']
exec(open('tools/census/r52_u7_sched_rows.py').read().replace('\nmain()\n','\n'))
e=open(sys.argv[1],'rb').read()
seq=[(ad,m,t) for ad,m,t in calls_of(dis(e,START,END-START)) if ad<=0x03799E90]
# true numbering: walk all calls, count appends; anchor to 252 at the end
items=[]
for ad,m,t in seq:
    r,code=identify(e,t)
    items.append((ad,t,[(h,cbs) for _,_,h,cbs,_ in r]))
n=sum(max(len(x[2]),0) for x in items)
print('calls',len(items),'appends',n, 'noappend',[hex(x[0]) for x in items if not x[2]][:20])
# assign rows: last append = 252
row=252-n+1
out=[]
for ad,t,aps in items:
    for h,cbs in aps:
        out.append((row,ad,t,h,cbs)); row+=1
import json
json.dump([(r,a,t,h,c) for r,a,t,h,c in out],open('D:/SkylineVice/target/wk-r52-u7/allrows.json','w'))
for r in out:
    if r[0] in (109,110,111,179,180,181,183,252): print(r)
print(out[0],out[-1])
