import re,csv,collections
S='D:/SkylineVice-wt/r39-f3/crates/skylinevice-arena-host/src/prim/'
def arr(src,name):
    m=re.search(r'const '+name+r'[^=]*=\s*&\[(.*?)\];',src,re.S)
    return {int(x.replace('_',''),16) for x in re.findall(r'0x([0-9a-fA-F_]{7,9})',re.sub(r'//[^\n]*','',m.group(1)))} if m else set()
kt=open(S+'startup_prim_keyedtarget.rs').read()
ke=open(S+'startup_prim_keyedextra.rs').read()
tf=open(S+'startup_prim_texfamily.rs').read()
tex=arr(kt,'TEXTURE_RETURNS');buf=arr(kt,'BUFFER_RETURNS');k650=arr(kt,'KEY650_OUTER_RETURNS')
print(len(tex),len(buf),len(k650))
m=re.search(r'EXISTING_ARM_RETURNS[^=]*=\s*&\[(.*?)\];',tf,re.S)
ex={int(x.replace('_',''),16) for x in re.findall(r'0x([0-9a-fA-F_]{7,9})',re.sub(r'//[^\n]*','',m.group(1)))} if m else set()
print('existing arm returns',len(ex))
W='D:/SkylineVice/target/wk-r39-f3/'
rows=list(csv.DictReader(open(W+'walk_all.tsv'),delimiter='\t'))
# map function -> root
root={}
for rt in ('064ADF50','0650C910','0643D700','05B98F70'):
    for r in csv.DictReader(open(W+f'walk_{rt}.tsv'),delimiter='\t'):
        if r['row']=='fn': root.setdefault(r['function'],set()).add(rt)
res=collections.defaultdict(list)
seen=set()
for r in rows:
    if r['row'] in('call','tail') and r['target_or_kind'] in('0386A690','0386BC10','0386A650'):
        s=int(r['site'],16);key=(s,r['target_or_kind'])
        if key in seen: continue
        seen.add(key)
        ret=s+5
        if r['windows']: st='site-window(per-callsite arm)'
        elif r['target_or_kind']=='0386A650': st='wrapper 0386A650 (outer ret checked at runtime)'
        elif ret in tex or ret in buf: st='admitted(keyedtarget table)'
        elif ret in ex: st='texfamily existing arm'
        else: st='UNADMITTED(stock replay)'
        res[st].append((r['function'],f'{s:08X}',r['target_or_kind'],sorted(root.get(r['function'],[]))))
for k,v in res.items():
    print(k,len(v))
    if k.startswith('UNADM') or k.startswith('wrapper'):
        for x in v:print('   ',x)
import json;json.dump({k:v for k,v in res.items()},open(W+'keyed-sites.json','w'))
