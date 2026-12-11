"""Finite read-only source collector. No build, test, title, GPU or payload export.

Default verifies generated evidence/contracts; --write writes only these two owned
files. Shader PCs/offsets are bytes. Raw ISA remains in the user's local archive.
"""
from pathlib import Path
import argparse
import bisect
from collections import Counter
import csv
import hashlib
import importlib.util
import io
import json
import re
import struct
import sys
from typing import Any

sys.dont_write_bytecode = True
BASE = '27f4553c48efb88a016e628b2f5c6a00c44f68a7'
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
MEMBER_SHA = 'e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9'
PINS = {
    (0,1427): ('0e6d0e164aed1e9c4676eb4f9ead05bcd62b4229c7b034e484acd017ebc0ff6a','ccaf8c52e66eea5e4916d0c92ef77c7396b6d05a449ad15b35121ae85fa0ea06',13311734,13317014),
    (1,1500): ('021b5e24cd37fdc675f030fd75a9107e4a8ba1ef97187d24716919b3193038c5','3f70221f3039df9b1d1ce304ff2acece912fc167febf536ba9462e1221994270',68085604,68125500),
    (0,1532): ('a12823f733e6b3cb59baf0c97a3897306f5aaeb86c18fce9724f1d33d482897d','48ecab3ced692c7ab5d2c43dbe0b1bc2864200199820988cd2cf686c64838f81',14225233,14238737),
    (1,1512): ('b8451295fdba469369b59252d725cbd0689056589d1aab80ffb44cc19ace5f2a','85e802e2680452c88807949ab22bcce6782fe79c3068b2fed9a16ea665c3fd5a',68475302,68498766),
    (0,103): ('484d53a975d20e914fbb4a7df4470f1a3df9d99acfe51727e588ae61b70c106b','034bfb80cbefc0be99243d6e6727cc295e3c1afce2df1a81f0e8d55646a30e57',451327,453575),
}
SOURCE_PINS = {
    'tools/census/r31_x3_mem.py':'9d9fe7355b7d9fdf8bbcf3c763147d9d84cfb782f5eace626b8f5e3a5fdb22d8',
    'tools/census/r55_n1_pass_slots.py':'bf4cab05ecba0dd6de06ba977e88a3293e4e091e36aa45fe170cc3762cf4e8dc',
    'crates/sv-shader/src/decode.rs':'656edb13ffb5217168aaf5baffc9294fe30313d35cdcb370e74f3a7c817df61d',
    'crates/sv-shader/src/optab.inc':'25958f1219cf77418e57fef123a599cc4f03fa399dda0bf57dc63adcca84f550',
    'crates/sv-shader/src/optab_ext.inc':'84dc2cc75c70f09063db396936622f822d015c55849e528df8331d2b674158ca',
    'crates/sv-shader/src/reflect.rs':'2b8f74f6c40820e3d022193fa7bfbf39948c93ac8ef45874d6b10a63d51aeb0f',
    'crates/sv-shader/src/mem/spirv.rs':'025c9c7f88b14d56f8656751a7afd10c03d49c0e1c809c01b49e14dd23fcd1b9',
    'crates/sv-shader/src/mem/lower.rs':'b989909df75d766f392315ffcb092e00fa10b8cbbdddcae3d6c9b61f0b46733d',
    'crates/sv-shader/src/ngg.rs':'78bb5941d88ea53d8aec892d0355379261e4d8bad59031b56f34bf7c0f00a6c0',
}
FORMS_SHA = '08a8a8d58ee5dd8c22669c400f3395735dc09b18d1bdda1b2ccff02acf671082'
SEMANTICS = {0x64D513E0:('type3',16),0x1DA5EFE3:('type10',100),
             0x47FCC77D:('type6-record',28),0xCBF6A2BD:('type6-index',2),
             0xC77B9D70:('type18',1280),0x2737F80B:('reserve-packet',4)}
SELECTED = [('ped_standard_muv',0),('ped_standard_muv',24),('default_spec_inst',0)]
UNKNOWN = frozenset({('unknown',)})


def digest(b):
    return hashlib.sha256(b).hexdigest()


def canonical(path):
    return path.read_bytes().replace(b'\r\n',b'\n')


def load(name,path):
    spec=importlib.util.spec_from_file_location(name,path)
    assert spec and spec.loader
    mod=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def atom(*x):
    return frozenset({x})


def scalar(st,raw,lit=None):
    if raw<128:return st[raw]
    if 128<=raw<=192:return atom('K',raw-128)
    if 193<=raw<=208:return atom('K',(-(raw-192))&0xffffffff)
    if raw==255 and lit is not None:return atom('K',lit)
    return UNKNOWN


def value(a):
    if len(a)==1:
        x=next(iter(a))
        if x[0]=='K':return x[1]
    return None


class Decoder:
    def __init__(self,repo,forms):
        self.mem=load('typed_shader_mem',repo/'tools/census/r31_x3_mem.py')
        self.names={}
        for path in ('crates/sv-shader/src/optab.inc','crates/sv-shader/src/optab_ext.inc'):
            for e,o,n in re.findall(r'\(Enc::(\w+),\s*(0x[0-9a-fA-F]+|\d+),\s*"(\w+)"\)',(repo/path).read_text()):
                k=e,int(o,0)
                assert k not in self.names or self.names[k]==n
                self.names[k]=n
        self.forms={}
        for line in forms.read_text().splitlines():
            p=line.split()
            if len(p)==4 and p[3].isdigit():self.forms[p[1],p[2],int(p[3])]=p[0].lower()

    def classify(self,w,w1):
        c=self.mem.classify(w,w1)
        if not c:return None
        e,o,n=c
        # Exact corrections to the older Python helper, from pinned decode.rs.
        if e=='VOP2' and o in (0x37,0x38):n+=1
        if e=='VOP3' and o in (0x342,0x35a):n=2
        if e=='VINTRP':o=(w>>16)&3
        if e=='MUBUF':o=(w>>18)&255
        if e=='MTBUF':o=((w>>16)&7)|(((w1>>21)&1)<<3)
        return e,o,n

    def cfg(self,code,debug_edges):
        assert len(code)%4==0
        w=struct.unpack('<%dI'%(len(code)//4),code)
        by={};succ={};todo=[0];errors=[]
        while todo:
            pc=todo.pop()
            if pc in by:continue
            if not 0<=pc<len(w):errors.append(dict(kind='outside',pc=pc*4));continue
            c=self.classify(w[pc],w[pc+1] if pc+1<len(w) else 0)
            if not c:errors.append(dict(kind='unknown-encoding',pc=pc*4));continue
            e,o,n=c
            nm=self.names.get((e,o)) or self.forms.get((e,'base',o))
            if not nm or pc+n>len(w):
                errors.append(dict(kind='unknown-opcode-or-truncated',pc=pc*4,encoding=e,op=o));continue
            by[pc]=(pc,e,o,n,nm)
            if nm in ('s_setpc_b64','s_swappc_b64','s_call_b64','s_rfe_b64'):
                errors.append(dict(kind='indirect-control',pc=pc*4,name=nm));succ[pc]=[];continue
            if nm in ('s_endpgm','s_endpgm_saved'):ns=[]
            elif 'cdbg' in nm and not debug_edges:ns=[pc+n]
            elif nm=='s_branch' or nm.startswith('s_cbranch'):
                off=struct.unpack('<h',struct.pack('<H',w[pc]&65535))[0]
                ns=[pc+1+off]+([] if nm=='s_branch' else [pc+n])
            else:ns=[pc+n]
            succ[pc]=ns;todo+=ns
        occupied=set()
        for pc,e,o,n,nm in sorted(by.values()):
            for j in range(pc,pc+n):
                assert j not in occupied,('overlapping decode',pc*4)
                occupied.add(j)
        return w,sorted(by.values()),succ,errors


def step(old,i,w,lanes):
    st=list(old);pc,e,o,n,nm=i;a=w[pc];b=w[pc+1] if n>1 else 0
    lit=w[pc+n-1] if n>1 else None
    if e in ('SOP1','SOP2','SOPK'):
        d=(a>>16)&127
        cnt=2 if nm.endswith(('_b64','_u64','_i64')) or 'saveexec' in nm else 1
        if nm.startswith(('s_bcnt','s_ff','s_flbit')):cnt=1
        if nm in ('s_mov_b32','s_mov_b64'):
            for j in range(cnt):
                st[d+j]=scalar(old,(a&255)+j,lit) if (a&255)<128 else (scalar(old,a&255,lit) if j==0 else atom('K',0))
        elif not (nm.startswith('s_cmp') or nm in ('s_setpc_b64','s_rfe_b64','s_waitcnt_vscnt')):
            for j in range(cnt):st[d+j]=atom('D',pc,j)
        if 'saveexec' in nm:st[126]=st[127]=atom('D',pc,'exec')
    elif e=='SMEM' and (o<5 or 8<=o<=12):
        for j in range([1,2,4,8,16][o if o<5 else o-8]):st[((a>>6)&127)+j]=atom('L',pc,j)
    elif e=='VOP1' and nm=='v_readfirstlane_b32':st[(a>>17)&127]=atom('D',pc,0)
    elif e=='VOPC':
        if (a&511)==249 and n>1 and (b>>15)&1:d=(b>>8)&127
        else:d=126 if 'cmpx' in nm else 106
        st[d]=st[d+1]=atom('D',pc,0)
    elif e=='VOP3' and nm=='v_readlane_b32':
        k=((b&511)-256,value(scalar(old,(b>>9)&511)))
        # Strict positive-proof path: never infer a descriptor through VGPR
        # spills without the native complete write-footprint/private-lane proof.
        st[a&127]=UNKNOWN
    elif e=='VOP3' and nm=='v_writelane_b32':
        k=(a&255,value(scalar(old,(b>>9)&511)))
        if k in lanes:st[lanes[k]]=UNKNOWN
    elif e=='VOP3' and o<256:
        d=126 if 'cmpx' in nm else a&127
        st[d]=st[d+1]=atom('D',pc,0)
    elif e=='VOP3' and nm in ('v_add_co_u32','v_sub_co_u32','v_subrev_co_u32','v_addc_co_u32'):
        d=(a>>8)&127;st[d]=st[d+1]=atom('D',pc,0)
    if e in ('VOP1','VOP2','VOP3','VOP3P','VINTRP') and nm not in ('v_readlane_b32','v_readfirstlane_b32','v_writelane_b32'):
        vd=(a&255) if e in ('VOP3','VOP3P') else ((a>>17)&255 if e!='VINTRP' else (a>>18)&255)
        for (v,l),idx in lanes.items():
            if v==vd:st[idx]=UNKNOWN
    return tuple(st)


class Analysis:
    def __init__(self,decoder,code):
        self.w,self.ins,self.succ,self.errors=decoder.cfg(code,False)
        assert not self.errors,self.errors
        self.by={i[0]:i for i in self.ins}
        lane_keys=sorted({(self.w[pc]&255,((self.w[pc+1]>>9)&511)-128)
                         for pc,e,o,n,nm in self.ins if nm=='v_writelane_b32'
                         and 128<=((self.w[pc+1]>>9)&511)<=192})
        lanes={k:128+j for j,k in enumerate(lane_keys)}
        self.states={0:tuple([atom('S',j) for j in range(128)]+[UNKNOWN]*len(lanes))}
        todo=[0]
        while todo:
            pc=todo.pop();out=step(self.states[pc],self.by[pc],self.w,lanes)
            for t in self.succ[pc]:
                assert t in self.by
                if t not in self.states:self.states[t]=out;todo.append(t)
                else:
                    old=self.states[t];new=tuple(a|b for a,b in zip(old,out))
                    if old!=new:self.states[t]=new;todo.append(t)

    def origin(self,syms: Any,vsharp: bool,depth: int=0) -> tuple[Any,...]:
        if depth>20:return ('unknown-depth',)
        vals: list[tuple[Any,...]]=[next(iter(x)) if len(x)==1 else ('join',) for x in syms]
        if not vals:return ('unknown-empty',)
        t=vals[0]
        if t[0]=='S' and all(v==('S',t[1]+j) for j,v in enumerate(vals)):
            return ('direct' if vsharp else 'ptr',t[1],0)
        if t[0]=='L' and all(v==('L',t[1],t[2]+j) for j,v in enumerate(vals)):
            pc=t[1];o=self.by[pc][2];sb=(self.w[pc]&63)*2
            base=self.origin(self.states[pc][sb:sb+(4 if o>=8 else 2)],o>=8,depth+1)
            b=self.w[pc+1];imm=((b&0x1fffff)^0x100000)-0x100000;dyn=b>>25!=125
            if base[0]=='ptr' and not dyn and o<5:return ('table',base[1],base[2]+imm+4*t[2])
            return ('chain',base,pc*4,imm+4*t[2],dyn)
        # Do not silently reinterpret reconstructed descriptors, CFG joins or
        # dynamic origins as no access. Keep the definition sites reproducible.
        return ('unresolved',tuple(tuple(sorted(x,key=repr)) for x in syms))

    def operands(self,i):
        pc,e,o,n,nm=i;a=self.w[pc];b=self.w[pc+1] if n>1 else 0
        if e=='SMEM':return dict(sdata=(a>>6)&127,sbase=(a&63)*2,immediate_bytes=((b&0x1fffff)^0x100000)-0x100000,soffset_sgpr=b>>25,dwords=[1,2,4,8,16][o if o<5 else o-8] if o<5 or 8<=o<=12 else None)
        if e in ('MUBUF','MTBUF'):return dict(srsrc=((b>>16)&31)*4,vdata=(b>>8)&255,vaddr=b&255,immediate_bytes=a&4095,offen=(a>>12)&1,idxen=(a>>13)&1,soffset_raw=b>>24,tfe=(b>>23)&1,lds=(a>>16)&1)
        if e=='MIMG':return dict(srsrc=((b>>16)&31)*4,ssamp=((b>>21)&31)*4,dmask=(a>>8)&15)
        if e in ('SOP1','SOP2','SOPK','SOPC'):
            return dict(destination=(a>>16)&127,source0_raw=a&255,source1_raw=(a>>8)&255,immediate16=a&65535,literal_hex=f'{self.w[pc+n-1]:08X}' if n>1 else None)
        if e=='SOPP':return dict(immediate16=a&65535)
        if e in ('VOP3','VOP3P'):return dict(destination=a&255,sources_raw=[(b>>(9*k))&511 for k in range(3)],sdst=(a>>8)&127)
        if e in ('VOP1','VOP2','VOPC'):return dict(destination=(a>>17)&255,source0_raw=a&511,vsource1=(a>>9)&255,sdwa_fields_hex=f'{b:08X}' if a&511==249 else None)
        return dict(encoding=e,opcode=o)

    def receipt(self,i,code):
        pc,e,o,n,nm=i
        return dict(pc=pc*4,name=nm,encoding=e,opcode=o,bytes=4*n,
                    instruction_sha256=digest(code[pc*4:(pc+n)*4]),operands=self.operands(i))

    def memory(self):
        out=[]
        for i in self.ins:
            pc,e,o,n,nm=i;st=self.states[pc]
            if e=='SMEM' and (o<5 or 8<=o<=12):
                sb=(self.w[pc]&63)*2;origin=self.origin(st[sb:sb+(4 if o>=8 else 2)],o>=8)
            elif e in ('MUBUF','MTBUF','MIMG'):
                sb=((self.w[pc+1]>>16)&31)*4;origin=self.origin(st[sb:sb+(8 if e=='MIMG' else 4)],True)
            elif e=='FLAT':origin=('unresolved-flat',)
            else:continue
            out.append((i,origin))
        return out

    def descriptor_loads(self,i):
        pc,e,o,n,nm=i
        sb=(self.w[pc]&63)*2 if e=='SMEM' else ((self.w[pc+1]>>16)&31)*4
        vals=self.states[pc][sb:sb+4]
        return sorted({v[1]*4 for x in vals for v in x if v[0]=='L'})


def covers(extent,spans):
    """Total byte coverage, not byte count sum (overlap never fills a hole)."""
    end=0
    for a,b in sorted(spans):
        assert 0<=a<=b<=extent
        if a>end:return False
        end=max(end,b)
    return end==extent


def collect_cpu(repo):
    elf=load('typed_shader_elf',repo/'tools/census/r52_u4/elf.py')
    assert digest(elf.m)==ELF_SHA
    eh=next(p for p in elf.PH if p[0]==0x6474E550);va,off=eh[3],eh[2]
    assert elf.m[off:off+4]==b'\x01\x1b\x03\x3b'
    fdes={}
    for j in range(struct.unpack_from('<I',elf.m,off+8)[0]):
        pc,rel=struct.unpack_from('<ii',elf.m,off+12+8*j);fde,start=va+rel,va+pc
        begin,size=struct.unpack('<iI',elf.read(fde+8,8));assert fde+8+begin==start
        fdes[start]=start+size
    starts=sorted(fdes)
    # No retire/drain census: only producer, binder, usertable cook/layout/emitter.
    sites=[0x00925250,0x00925280,0x009252B0,0x009252F0,0x00925400,
           0x065426C0,0x065358F0,0x014435C0,0x0653C3A0,0x014A8070,0x0653C670,
           0x03DF1297,0x03DF0FF7,0x03DF1364,0x03DF1370,0x038D757B,
           0x085146BE,0x08514768,0x08515298,0x085152CA,0x085152EA,
           0x08515307,0x0008E42A,0x0851FC70,
           0x009365D6,0x009365D9,0x009365E3]
    rows=[];functions={}
    for site in sites:
        a=starts[bisect.bisect_right(starts,site)-1];b=fdes[a]
        assert a<=site<b
        code=elf.read(a,b-a);ins=list(elf.cs.disasm(code,a))
        assert ins and ins[-1].address+ins[-1].size==b
        functions[f'{a:08X}']=dict(start=a,end=b,sha256=digest(code))
        k=next(k for k,i in enumerate(ins) if i.address==site)
        part=ins[max(0,k-2):k+5];lo=part[0].address;hi=part[-1].address+part[-1].size
        rows.append(dict(site=f'{site:08X}',fde_start=f'{a:08X}',start=lo,end=hi,
                         bytes=elf.read(lo,hi-lo).hex(),instructions=[elf.fmt(i) for i in part]))
    return dict(elf_sha256=ELF_SHA,functions=list(functions.values()),aligned_spans=rows)


def table(rows):
    out=io.StringIO(newline='');w=csv.writer(out,delimiter='\t',lineterminator='\n')
    w.writerow(['effect','pass','family','ordinal','semantic','resource','table','qword','access','receipt','limit'])
    w.writerows(rows)
    return out.getvalue()


def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--write',action='store_true')
    ap.add_argument('--archive',type=Path,default=Path('D:/SkylineVice/target/shader-cache/r380/shaders.rpf'))
    ap.add_argument('--forms',type=Path,default=Path('D:/SkylineVice/external/AnyPS5/tools/gfx1013_isa_forms.txt'))
    args=ap.parse_args();out=Path(__file__).resolve().parent;repo=out.parents[2]
    for p,h in SOURCE_PINS.items():assert digest(canonical(repo/p))==h,('source changed',p)
    assert digest(args.forms.read_bytes())==FORMS_SHA,'local independent ISA forms changed'
    parser=load('typed_shader_passslots',repo/'tools/census/r55_n1_pass_slots.py')
    with args.archive.open('rb') as f:f.seek(parser.MEMBER[0]);data=f.read(parser.MEMBER[1])
    assert digest(data)==MEMBER_SHA
    _,effects=parser.parse(data)
    r=parser.Cur(data,0);assert data[r.take(4):4]==b'SGD5';r.take(8)
    for _ in range(r.u32()):r.sized()
    r.sized();stages=[]
    for family in range(6):
        fam=[]
        for ordinal in range(r.u32()):
            name=r.name();r.take(1);lo,hi=r.sized();extra=r.take(8);meta=r.take(0x90);r.sized()
            fam.append(dict(family=family,ordinal=ordinal,name=name,carrier_start=lo,carrier_bytes=hi-lo,
                            carrier_sha256=digest(data[lo:hi]),metadata_start=meta,
                            metadata_sha256=digest(data[meta:meta+0x90]),layout_word=struct.unpack_from('<Q',data,meta+8)[0],
                            stage_key=f'{struct.unpack_from("<Q",data,extra)[0]:016X}'))
        stages.append(fam)
    decoder=Decoder(repo,args.forms)
    cache: dict[tuple[int,int],dict[str,Any]]={}
    passes: list[dict[str,Any]]=[]
    contracts=[];all_accesses=0
    for effect,pid in SELECTED:
        _,refs,off,count,sides=next(e for e in effects if e[0]==effect)
        assert pid<count
        row=data[off+24*pid:off+24*(pid+1)]
        selected=[stages[f][refs[f][sel-1]] for f,sel in enumerate(row[:6]) if sel]
        assert {s['family'] for s in selected}<={0,1}
        layout,used=parser.layout([s['layout_word'] for s in selected],[x!=255 for x in row[18:22]])
        assert layout==[2,4,6,255,0,255,10,2,8,1,255,0] and used==12
        tables: list[dict[str,Any]]=[]
        targets: dict[tuple[int,int],dict[str,Any]]={}
        for user,sid in enumerate(row[18:22]):
            if sid==255:continue
            lo,hi=sides[sid];block,entries=parser.cook(data,(lo,hi))
            ent=[]
            for t,h,k,fl,q in entries:
                if h in SEMANTICS:
                    nm,stride=SEMANTICS[h]
                    ent.append(dict(table=t,semantic=f'{h:08X}',resource=nm,kind=k,flags=fl,qword=q,byte_offset=q*8,stride=stride))
                    assert t=='A';targets[(layout[user],8*q)]=ent[-1]
            tables.append(dict(user_table=user,side_index=sid,member_start=lo,bytes=hi-lo,
                               sha256=digest(data[lo:hi]),block_qwords=block,entries=ent))
        stage_rows=[]
        for s in selected:
            key=s['family'],s['ordinal'];h,meta_h,lo,meta=PINS[key]
            assert (s['carrier_sha256'],s['metadata_sha256'],s['carrier_start'],s['metadata_start'])==(h,meta_h,lo,meta)
            if key not in cache:
                car=data[lo:lo+s['carrier_bytes']];assert car[:8]==b'sgaProg\0'
                hl,cl=struct.unpack_from('<II',car,8);code=car[16+hl:];assert len(code)==cl
                a=Analysis(decoder,code);dw,di,ds,de=decoder.cfg(code,True)
                mem=a.memory();base=8 if s['family']==0 else 0
                inventory=[]
                for i,origin in mem:
                    rec=a.receipt(i,code);rec['origin']=origin
                    inventory.append(rec)
                cache[key]=dict(**s,user_sgpr_base=base,code_member_start=lo+16+hl,code_bytes=cl,
                    code_sha256=digest(code),header_sha256=digest(car[16:16+hl]),
                    normal_reachable_instructions=len(a.ins),normal_extent=max(pc+n for pc,e,o,n,nm in a.ins)*4,
                    normal_cfg_errors=a.errors,debug_external_frontiers=de,
                    debugger_branch_receipts=[a.receipt(i,code) for i in a.ins if 'cdbg' in i[4]],
                    supplementary_opcode_rows=sorted({(e,o,nm) for pc,e,o,n,nm in a.ins if (e,o) not in decoder.names}),
                    branch_edges=[dict(pc=pc*4,name=nm,successors=[t*4 for t in a.succ[pc]])
                                  for pc,e,o,n,nm in a.ins if nm=='s_branch' or nm.startswith('s_cbranch')],
                    memory_inventory=inventory,
                    unresolved_descriptor_uses=[rec for rec in inventory if rec['origin'][0].startswith(('unknown','unresolved'))],
                    indirect_chain_uses=[rec for rec in inventory if rec['origin'][0]=='chain'],
                    memory_counts=dict(Counter(i[4] for i,o in mem)),
                    _analysis=a,_code=code)
            item=cache[key]
            a: Analysis=item['_analysis']
            code: bytes=item['_code']
            base: int=item['user_sgpr_base']
            accesses: list[dict[str,Any]]=[]
            for i,origin in a.memory():
                if origin[0]!='table':continue
                target=targets.get((origin[1]-base,origin[2]))
                if not target:continue
                # This is data usage of the fetched V#, not an s_load declaration.
                assert i[1] in ('SMEM','MUBUF','MTBUF') and (i[1]!='SMEM' or i[2]>=8)
                rec=a.receipt(i,code);rec.update(target)
                loadpcs=a.descriptor_loads(i);assert len(loadpcs)==1
                rec['descriptor_load']=a.receipt(a.by[loadpcs[0]//4],code)
                rec['origin_user_dword']=origin[1]-base
                rec['access']='read'
                rec['native_requirement']=dict(
                    default_kind='StorageBuffer',
                    optional_kind='UniformBuffer only for scalar-only Type10 if actual lowerer opts.prefer_uniform',
                    read_only=True,needs_stride=target['resource'] in ('type18','reserve-packet'),
                    stride_bytes=target['stride'],
                    final_requirement='join real final stage-local SPIR-V descriptor identity, queries, physical access widths, bounds and robustness; not executed here')
                # Context is decoded, not raw ISA export. It preserves predicates and
                # arithmetic without claiming a numeric range/liveness theorem.
                k=a.ins.index(i)
                rec['preceding_context']=[a.receipt(x,code) for x in a.ins[max(0,k-14):k]]
                accesses.append(rec)
            expected_reads = {
                (0,1427): {'type18':2},
                (1,1500): {'type10':8,'reserve-packet':6},
                (0,1532): {'type10':14,'type18':2},
                (1,1512): {'type10':14,'reserve-packet':6},
                (0,103): {},
            }
            assert dict(Counter(x['resource'] for x in accesses)) == expected_reads[key], ('positive read ledger changed',key)
            stage_rows.append(dict(family=s['family'],ordinal=s['ordinal'],positive_direct_reads=accesses,
                                   positive_direct_read_count=len(accesses),
                                   final_spirv_reflection_verified=False,absence_or_pruning_authorized=False))
            all_accesses+=len(accesses)
            for t in tables:
                for e in t['entries']:
                    pcs=[f'{x["pc"]:X}' for x in accesses if x['semantic']==e['semantic']]
                    contracts.append((effect,pid,s['family'],s['ordinal'],e['semantic'],e['resource'],t['user_table'],e['qword'],
                        'positive-direct-read' if pcs else 'conservative-not-noaccess',','.join(pcs) if pcs else 'whole actual owner-issued content domain',
                        'no per-extension shrink; initialized coverage + coherent source + final reflection + completion required'))
        passes.append(dict(effect=effect,pass_index=pid,pass_member_start=off+24*pid,
                           pass_row_sha256=digest(row),side_indices=list(row[18:22]),user_layout=layout,
                           user_dwords=used,tables=tables,stages=stage_rows))
    # Formal conservative receipt checker: an admitted whole descriptor domain
    # cannot contain a CPU pool tail/hole. These are mathematical checks, not
    # synthetic title observations or runtime fixtures.
    equations=[]
    for g,(cfg,n) in enumerate(zip((64,64,96,32),(2,2,3,1))):
        extent=6*cfg;spans=[[0,128*n],[4*cfg,4*cfg+64*n]]
        assert cfg==32*n and covers(extent,spans)
        equations.append(dict(group=g,cfg=cfg,source_rows=n,extent_bytes=extent,
                              initialized_spans=spans,complete=True))
    assert not covers(384,[[0,128],[256,320]])
    assert not covers(512,[[0,256]])
    assert covers(300,[[0,100],[100,200],[200,300]])
    assert not covers(56,[[0,28]]) # One extension does not cover cross-indexed records.
    result: dict[str,Any]=dict(kind='finite-source-world-typed-shader-reads',baseline=BASE,
        runtime='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542',
        initialized_interval_contract_verified=True,production_gate=False,
        unconditional_selected_access_closure=False,final_spirv_reflection_verified=False,
        runtime_observed=False,loaded_world_material_selection_proved=False,
        type6_same_extension_range_proved=False,noaccess_or_pruning_authorized=False,
        debugger_scope='Normal native policy matches pinned decode.rs: cdbg branches fall through; external debugger callbacks remain explicit unclosed frontiers, not no-access.',
        archive=dict(member_offset=parser.MEMBER[0],member_bytes=parser.MEMBER[1],member_sha256=MEMBER_SHA),
        source_pins=SOURCE_PINS,local_forms_sha256=FORMS_SHA,
        extractor_canonical_sha256=digest(canonical(Path(__file__))),
        canonical_text_scope='LF-normalized Git bytes; raw binaries have independent byte hashes',
        cpu=collect_cpu(repo),passes=passes,
        stages=[{k:v for k,v in x.items() if not k.startswith('_')} for x in cache.values()],
        initialized_packet_equations=equations,
        conservative_receipt=dict(
            access_overapproximation='all byte positions in actual descriptor domain [0,E), independent of predicates, indices and unknown/no-direct-access cases',
            exact_obligation='[0,E) AND every physical final-module backing read (including width expansion) are covered by retained initialized spans from actual owner-issued content publications of the same captured generation; upload reads only those spans',
            final_access_gate='closed until actual final-module width/bounds/robustness and source-equivalent OOB semantics are proved; reflection identity alone is insufficient',
            u16_tail='mem/lower.rs uses32bit loads for16bit data; an odd Type6 index count does not prove initialized4byte coverage of the final element; no fabricated tail padding',
            reject_if='any byte uncovered, stale/mixed generation, unknown alias identity, missing real source ownership, or reflected descriptor use outside the retained domain',
            type6='retain every initialized range publication in the actual selected record/index bank; never reduce to own extension; uncovered possible bytes remain a closed native admission gate',
            packet='full frame packet is source-initialized only under original whole-group counts/config; independent default owns initialized576 bytes',
            no_fabrication='no zero-fill of unknown source bytes, free-list/pool-tail copy, remap/clamp of dynamic indices, fake pass objects or TLS mirror',
            lifecycle='owner-issued content leases survive overwrite and destruction through real recording/submission completion, not CPU bank age or return word'),
        counts=dict(selected_passes=len(passes),selected_stages=len(cache),contracts=len(contracts),positive_direct_reads=all_accesses,
                    unresolved_normal_descriptor_uses=sum(len(x['unresolved_descriptor_uses']) for x in cache.values()),
                    dynamic_or_nested_descriptor_chain_uses=sum(len(x['indirect_chain_uses']) for x in cache.values())),
        limits=['Positive direct reads are exact; unknown descriptor origins are retained as unknown, never no-access.',
                'No final lowerer/SPIR-V execution was performed. Reflection may add requirements; receipt admission must inspect the real final module.',
                'Full source lifetime issuer, installed initialized content publications and completion wiring are parent work.',
                'CPU raw type3 return behavior is unchanged and is not re-censused here.'])
    outputs={'evidence.json':json.dumps(result,indent=2,sort_keys=True)+'\n','contracts.tsv':table(contracts)}
    for name,text in outputs.items():
        path=out/name
        if args.write:path.write_text(text,encoding='utf-8',newline='\n')
        else:assert path.read_text(encoding='utf-8')==text,('stale evidence',name)
    print(json.dumps(dict(mode='write' if args.write else 'verify',**result['counts'],
                         initialized_interval_contract_verified=True,production_gate=False,
                         unconditional_selected_access_closure=False),indent=2))


if __name__=='__main__':
    main()
