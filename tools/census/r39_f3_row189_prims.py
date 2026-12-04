import sys,csv,collections,bisect
from pathlib import Path
sys.path.insert(0,'D:/SkylineVice-wt/r39-f3/tools/title-startup')
import census_join as cj
st=cj.Stage(Path('D:/SkylineVice'))
W=sorted((lo-cj.BIAS,hi-cj.BIAS,Path(f).name,l) for lo,hi,f,l in st.patch_windows)
def cov(a,n=16):
    return [w for w in W if w[1]>a and w[0]<a+n]
rows=list(csv.reader(open('D:/SkylineVice/target/census/r24-gates-master.tsv',encoding='utf-8'),delimiter='\t'))
sel=[r for r in rows[1:] if r[1].startswith(('row189','row175+row189')) and r[9]!='closed' and r[4]=='uncovered' and (not r[5].strip() or r[5].strip().startswith(('-','none')))]
g=collections.defaultdict(list)
for r in sel:g[r[3].split(' ')[0] if r[3][:1].isalnum() else r[3]].append(r)
out=[]
for k,v in sorted(g.items(),key=lambda x:-len(x[1])):
    try:a=int(v[0][3].split()[0],16)
    except: a=None
    c=cov(a) if a else []
    print(len(v),k,v[0][3][9:60] if a else v[0][3][:60],'ENTRY-COVERED' if c else 'entry-bare',[f'{x[2]}:{x[3]}' for x in c][:2],'stages',sorted({x[1][-8:] for x in v})[:4])
