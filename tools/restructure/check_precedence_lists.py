import subprocess,re,sys
base='183b2c63'
brs=['p2/banks','p2/phg123','p2/phg45','p2/facades','p2/post','p2/world','p2/arena']
def show(rev,p):
    return subprocess.run(['git','show',f'{rev}:{p}'],capture_output=True).stdout.decode('utf8','replace')
def block(s,name):
    m=re.search(r'static '+name+r'\b[^=]*=',s)
    if not m: return None
    a=m.end(); 
    e1=s.find('];',a); e2=s.find('v.sort_unstable();',a)
    e=min(x for x in (e1,e2) if x>0)
    return a,e
def toks(s,name):
    b=block(s,name)
    return re.findall(r'sym!\("([^"]+)"\)|\b(0x[0-9A-Fa-f_]{6,})',s[b[0]:b[1]]) if b else []
def names(s,name): return [a or b for a,b in toks(s,name)]
fix='--fix' in sys.argv
for p,lists in (('crates/sv-prim/src/startup_prim_texfamily.rs',['EXISTING_ARM_RETURNS']),('crates/sv-prim/src/startup_prim_keyedtarget.rs',['TEXTURE_ARM_RETURNS','KEY650_ARM_OUTER_RETURNS','BUFFER_ARM_RETURNS','ROOT_ARM_RETURNS'])):
    cur=open(p,'rb').read().decode('utf8')
    for L in lists:
        b=names(show(base,p),L); exp=list(b)
        for br in brs:
            x=set(names(show(br,p),L))
            exp=[t for t in exp if t in x]
            add=[t for t in names(show(br,p),L) if t not in b]
            assert not add,(br,L,add)
        c=names(cur,L)
        miss=[t for t in exp if t not in c]; extra=[t for t in c if t not in exp]
        print(L,'base',len(b),'expected',len(exp),'current',len(c),'missing',len(miss),'extra',len(extra)); 
        if miss: print('   missing:',miss)
        if extra: print('   extra:',extra)
        if fix and miss:
            a,e=block(cur,L)
            nl='\r\n' if '\r\n' in cur else '\n'
            ins=''.join('        sv_core::sym!("%s") as u32,%s'%(t,nl) if not t.startswith('0x') else '        %s,%s'%(t,nl) for t in miss)
            body=cur[a:e]; k=body.rfind(nl)+len(nl)
            cur=cur[:a]+body[:k]+ins+body[k:]+cur[e:]
    if fix: open(p,'wb').write(cur.encode('utf8'))
