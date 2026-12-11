"""Offline provider/order evidence extraction. No title execution or IDA writes.
Only writes adjacent evidence.json (unless --inspect is selected).
"""
from pathlib import Path
import argparse, bisect, csv, hashlib, importlib.util, json, struct, subprocess
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
from typing import Any
from capstone.x86_const import X86_OP_MEM, X86_REG_RIP, X86_OP_IMM, X86_OP_REG

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
ROOT = Path('D:/SkylineVice')
TITLE_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
CS = Cs(CS_ARCH_X86, CS_MODE_64); CS.detail = True

def digest(b): return hashlib.sha256(b).hexdigest()

class Image:
    def __init__(self, path):
        self.path = Path(path); self.carrier = self.path.read_bytes(); b = self.carrier
        self.segments = []
        if b[:4] != b'\x7fELF':
            count = struct.unpack_from('<H', b, 24)[0]
            hdr = 32 + 32*count
            assert b[hdr:hdr+4] == b'\x7fELF'
            h = struct.unpack_from('<16sHHIQQQIHHHHHH', b, hdr)
            ph = [struct.unpack_from('<IIQQQQQQ', b, hdr+h[5]+i*h[9]) for i in range(h[10])]
            out = bytearray(max(p[2]+p[5] for p in ph))
            out[:64+56*len(ph)] = b[hdr:hdr+64+56*len(ph)]
            for i in range(count):
                typ, off, packed, size = struct.unpack_from('<QQQQ', b, 32+32*i)
                if typ & 0x800:
                    p = ph[(typ >> 20) & 0xfff]
                    assert packed == size == p[5], 'compressed SELF is unsupported by this reader'
                    raw = b[off:off+size]; assert len(raw) == size
                    out[p[2]:p[2]+size] = raw
                    self.segments.append(dict(index=i, type=hex(typ), carrier_offset=off,
                        size=size, elf_offset=p[2], sha256=digest(raw)))
            b = bytes(out)
        self.b = b
        h = struct.unpack_from('<16sHHIQQQIHHHHHH', b)
        self.ph = [struct.unpack_from('<IIQQQQQQ', b, h[5]+i*h[9]) for i in range(h[10])]
        self.tags = {}; self.dynamic = []
        p = next(p for p in self.ph if p[0] == 2)
        for off in range(p[2], p[2]+p[5], 16):
            t,v = struct.unpack_from('<qQ', b, off)
            if not t: break
            self.tags[t] = v; self.dynamic.append((t,v))
        self.sce = next((p[2] for p in self.ph if p[0] == 0x61000000), 0)
        self.symbols = []
        if 0x6100003f in self.tags:
            if 0x61000039 in self.tags:
                so = self.sce+self.tags[0x61000039]; st = self.sce+self.tags[0x61000035]
            else:
                def file_offset(va):
                    p = next(p for p in self.ph if p[3] <= va < p[3]+p[5])
                    return p[2]+va-p[3]
                so = file_offset(self.tags[6]); st = file_offset(self.tags[5])
            for off in range(so, so+self.tags[0x6100003f], 24):
                n,info,other,sh,value,size = struct.unpack_from('<IBBHQQ',b,off)
                name = b[st+n:b.find(b'\0',st+n)].decode('ascii',errors='replace')
                self.symbols.append(dict(index=(off-so)//24,name=name,info=info,section=sh,va=value,size=size))
    def identities(self):
        alphabet='ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-'
        def encoded(v):
            out=alphabet[v & 63]; v >>= 6
            while v: out=alphabet[v & 63]+out; v >>= 6
            return out
        if 5 in self.tags:
            h=next(h for h in self.ph if h[3]<=self.tags[5]<h[3]+h[5])
            st=h[2]+self.tags[5]-h[3]
        else: st=self.sce+self.tags[0x61000035]
        rows=[]
        kinds={0x6100000d:'export-module',0x61000043:'export-module',0x6100000f:'import-module',
            0x61000045:'import-module',0x61000013:'export-library',0x61000047:'export-library',
            0x61000015:'import-library',0x61000049:'import-library'}
        for t,v in self.dynamic:
            if t not in kinds: continue
            n=st+(v & 0xffffffff)
            rows.append(dict(kind=kinds[t],tag=hex(t),raw=f'{v:016X}',id=encoded(v>>48),
                name=self.b[n:self.b.find(b'\0',n)].decode('ascii')))
        return rows
    def read(self, va, size):
        for p in self.ph:
            if p[3] <= va and va+size <= p[3]+p[5]: return self.b[p[2]+va-p[3]:p[2]+va-p[3]+size]
        raise ValueError(hex(va))
    def dis(self, va, size): return list(CS.disasm(self.read(va,size),va))
    def pin(self): return dict(path=str(self.path),size=len(self.carrier),sha256=digest(self.carrier),
        reconstructed_elf_sha256=digest(self.b),self_segments=self.segments)

def fmt(x):
    targets = [f'{x.address+x.size+o.mem.disp:08X}' for o in x.operands if o.type == X86_OP_MEM and o.mem.base == X86_REG_RIP]
    return f'{x.address:08X} {x.mnemonic} {x.op_str}' + (' ; '+','.join(targets) if targets else '')

def title_helpers():
    spec = importlib.util.spec_from_file_location('original',REPO/'tools/census/r52_u4/elf.py')
    assert spec is not None and spec.loader is not None
    e = importlib.util.module_from_spec(spec); spec.loader.exec_module(e)
    assert digest(e.m) == TITLE_SHA
    p = next(p for p in e.PH if p[0] == 0x6474E550); va,off = p[3],p[2]
    ends = {}
    for i in range(struct.unpack_from('<I',e.m,off+8)[0]):
        pc,r = struct.unpack_from('<ii',e.m,off+12+8*i); fde=va+r; start=va+pc
        begin,size=struct.unpack('<iI',e.read(fde+8,8)); assert fde+8+begin==start
        ends[start]=start+size
    return e,ends

def rip_census(e, ends, targets):
    """All executable bytes as displacement candidates; validate from FDE starts.
    Only RIP displacements ending the instruction or preceding imm8/imm16/imm32.
    This is not arbitrary pointer-store or indirect-alias closure.
    """
    import numpy as np
    starts=sorted(ends); candidates=set(); cache={}; rows=[]
    for lo,hi,off in e.code_segments():
        for p in range(lo,hi,4*1024*1024):
            n=min(4*1024*1024,hi-p)
            b=e.read(p,min(n+3,hi-p))
            if len(b)<4: continue
            disp=np.ndarray((len(b)-3,),dtype='<i4',buffer=b,strides=(1,))
            dest=disp.astype(np.int64)+np.arange(p+4,p+4+len(disp),dtype=np.int64)
            for target in targets:
                for tail in (0,1,2,4):
                    for i in np.flatnonzero(dest==target-tail):
                        pos=p+int(i)
                        a=starts[bisect.bisect_right(starts,pos)-1]
                        if a<=pos<ends[a]: candidates.add(a)
    for a in sorted(candidates):
        ins=list(e.cs.disasm(e.read(a,ends[a]-a),a)); cache[a]=ins
        assert ins and ins[-1].address+ins[-1].size==ends[a],f'candidate FDE decode failed {a:08X}'
        for i,x in enumerate(ins):
            for op in x.operands:
                if op.type==X86_OP_MEM and op.mem.base==X86_REG_RIP:
                    target=x.address+x.size+op.mem.disp
                    if target in targets:
                        rows.append(dict(target=f'{target:08X}',owner=f'{a:08X}',site=f'{x.address:08X}',
                            instruction=e.fmt(x),context=[e.fmt(y) for y in ins[max(0,i-2):i+5]]))
    return rows

def main():
    ap=argparse.ArgumentParser(); ap.add_argument('--inspect',action='store_true'); ap.add_argument('--function',action='append',default=[]); ap.add_argument('--global-ref',action='append',default=[])
    args=ap.parse_args()
    libc=Image(ROOT/'target/ps5-boot-input/sce_module/libc.prx')
    if args.inspect:
        print(json.dumps(libc.pin(),indent=2))
        for s in libc.symbols:
            if any(n in s['name'] for n in ['3GPpjQdAMTw','9rAeANT2tyE']):
                print(s)
                for x in libc.dis(s['va'],s['size']): print(fmt(x))
        e,ends=title_helpers()
        if args.global_ref:
            print(json.dumps(rip_census(e,ends,[int(x,16) for x in args.global_ref]),indent=2))
        for a in args.function:
            a=int(a,16)
            for x in e.dis(a,ends[a]-a): print(e.fmt(x))
        return
    e,ends=title_helpers()
    targets=[0xADB71E0,0xE639FD0,0xE639FF0]
    refs=rip_census(e,ends,targets)
    selected=set(int(r['owner'],16) for r in refs)
    selected.update(int(x,16) for x in '''01EB2ED0 0036E3F0 014A8520 0385A1C0 005D0100
003A4CA0 00001050 00001000 0847E1B0 00E8C1F0 00C0C220 00C0CED0
00FE6760 00FE65A0 01138580 03C54F80 0847E690 0847E8F0 041C5820 044960D0
0078B340 00121560 00892C00 000F1E00 00B88A10 02BBCBB0 03C54E50
0004FA10 00121380 00011550 000012D0 044960C0 084802F0 0627ABD0 0645C4D0'''.split())
    out: dict[str, Any] = dict(kind='static-provider-wait-order-checkpoint',parent='e8fa0c0cd8dbd0665f9eef481cc47e1de3f37062',
        runtime='7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542',title_sha256=TITLE_SHA,
        runtime_observed=False,loaded_module_identity_observed=False,installed=False,
        production_borrow_issuer_exists=False,deadlock_safe_capture_schedule_closed=False,
        selected_allocator_for_every_snapshot_closed=False,all_lock_holders_progress_closed=False,
        guest_guard_provider_identified=True,provider_build_to_executable_binding_proved=False,
        functions=[],sources=[],missing_sources=[],references=refs,guard_windows=[],diagnostic_windows=[])
    all_ins={}
    for a in sorted(selected):
        assert a in ends,f'no original FDE at {a:08X}'
        raw=e.read(a,ends[a]-a); ins=list(e.cs.disasm(raw,a)); all_ins[a]=ins
        assert ins and ins[-1].address+ins[-1].size==ends[a],hex(a)
        row=dict(va=f'{a:08X}',end=f'{ends[a]:08X}',size=len(raw),sha256=digest(raw),full_decode=True,
            transfers=[dict(site=f'{x.address:08X}',mnemonic=x.mnemonic,operand=x.op_str,
                bytes=bytes(x.bytes).hex()) for x in ins if x.mnemonic in ('call','jmp')])
        if len(raw)<=32768: row.update(bytes=raw.hex(),instructions=[e.fmt(x) for x in ins])
        else: row['limit']='large FDE hash and transfers only; selected lock windows and RIP spans retained separately'
        out['functions'].append(row)
        p=ROOT/'target/pseudoc'/f'{a:08X}'[:2]/f'{a:08X}.c'
        if p.exists(): out['sources'].append(dict(path=str(p.relative_to(ROOT)),sha256=digest(p.read_bytes())))
        else: out['missing_sources'].append(str(p.relative_to(ROOT)))
    # Explicit RIP guard-address publications; successful initializer fall-through ends at release.
    for r in refs:
        a=int(r['owner'],16); site=int(r['site'],16); ins=all_ins[a]
        idx=next(i for i,x in enumerate(ins) if x.address==site)
        r['classification']='non-address RIP load/store'
        if ins[idx].mnemonic!='lea': continue
        tail=ins[idx+1:idx+65]
        call=next((x for x in tail if x.mnemonic=='call'),None)
        r['classification']='address reference not followed by selected direct call within64 instructions'
        if call is None or call.operands[0].type!=X86_OP_IMM: continue
        t=call.operands[0].imm
        r['classification']=f'address reference first call {t:08X}'
        def canonical(reg):
            name=e.cs.reg_name(reg)
            aliases={'eax':'rax','ax':'rax','al':'rax','ah':'rax','ebx':'rbx','bx':'rbx','bl':'rbx','bh':'rbx',
                'ecx':'rcx','cx':'rcx','cl':'rcx','ch':'rcx','edx':'rdx','dx':'rdx','dl':'rdx','dh':'rdx',
                'edi':'rdi','di':'rdi','dil':'rdi','esi':'rsi','si':'rsi','sil':'rsi'}
            if name.startswith('r') and name[-1:] in ('d','w','b') and name[1:-1].isdigit(): return name[:-1]
            return aliases.get(name,name)
        live={canonical(ins[idx].operands[0].reg)}
        for y in ins[idx+1:ins.index(call)]:
            copied=(y.mnemonic=='mov' and len(y.operands)==2 and y.operands[0].type==X86_OP_REG
                and y.operands[1].type==X86_OP_REG and y.operands[0].size==8
                and canonical(y.operands[1].reg) in live)
            live.difference_update(canonical(reg) for reg in y.regs_access()[1])
            if copied: live.add(canonical(y.operands[0].reg))
        if 'rdi' not in live:
            r['classification']='unclassified argument provenance'; continue
        if int(r['target'],16) in (0xADB71E0,0xE639FF0) and t==0x8F66530:
            r['classification']='guard initializer acquire;argument traced from original RIP address'
            j=ins.index(call)
            k=next(k for k in range(j+1,len(ins)) if ins[k].mnemonic=='call')
            release=ins[k]
            assert release.operands[0].type==X86_OP_IMM and release.operands[0].imm==0x8F66540
            branches=[(i,x) for i,x in enumerate(ins[j+1:k],j+1) if x.mnemonic.startswith('j')]
            assert len(branches)==1,(hex(call.address),'initializer CFG not recognized')
            bi,branch=branches[0]
            assert branch.mnemonic=='je' and ins[bi-1].mnemonic=='test' and ins[bi-1].op_str=='eax, eax'
            assert branch.operands[0].type==X86_OP_IMM and not(call.address<=branch.operands[0].imm<=release.address)
            raw=e.read(call.address,release.address+release.size-call.address)
            out['guard_windows'].append(dict(guard=r['target'],owner=r['owner'],acquire=f'{call.address:08X}',
                release=f'{release.address:08X}',bytes=raw.hex(),instructions=[e.fmt(x) for x in ins[j:k+1]],
                no_intervening_title_call=True,only_branch_is_acquire_zero_skip=True,
                argument_publication=[e.fmt(x) for x in ins[idx:j]],
                object_choice_provenance='some policy windows inherit the default-object register from before acquire; not all select both objects inside this span'))
        elif int(r['target'],16)==0xE639FD0 and t==0x1050:
            r['classification']='diagnostic lock;argument traced from original RIP address'
            j=ins.index(call); k=next(k for k in range(j+1,len(ins)) if ins[k].mnemonic=='call')
            unlock=ins[k]
            assert unlock.operands[0].type==X86_OP_IMM and unlock.operands[0].imm==0x1000
            assert any(x.mnemonic=='int' and x.op_str=='0x41' for x in ins[j:k])
            assert not any(x.mnemonic.startswith('j') for x in ins[j:k])
            out['diagnostic_windows'].append(dict(owner=r['owner'],lock=f'{call.address:08X}',
                argument_publication=[e.fmt(x) for x in ins[idx:j]],
                unlock=f'{unlock.address:08X}',instructions=[e.fmt(x) for x in ins[j:k+1]],
                bytes=e.read(call.address,unlock.address+unlock.size-call.address).hex(),
                progress_requires_trap_resumption=True))
    assert len({w['acquire'] for w in out['guard_windows']})==len(out['guard_windows'])==513
    assert len({w['lock'] for w in out['diagnostic_windows']})==len(out['diagnostic_windows'])==77
    assert not any('unclassified' in r['classification'] or 'not followed' in r['classification'] for r in refs)
    out['reference_classification_scope']='all explicit RIP references classified;64-instruction original register-move trace;no arbitrary alias/indirect-address certificate'
    # Pin original LLE provider carriers and prove the extracted ELF's loadable bytes match.
    providers=[Image(ROOT/'target/pkgfs-cache/v1002-eboot/sce_module/libc.prx'),Image('F:/GTAVIPS5/sce_module/libc.prx')]
    out['libc']=dict(extracted_elf=libc.pin(),carriers=[],exports=[],imports=[])
    for p in providers:
        checks=[]
        for h in p.ph:
            if h[0]==1 and h[5]:
                b=p.read(h[3],h[5]); original=libc.read(h[3],h[5]); assert b==original
                checks.append(dict(va=f'{h[3]:08X}',size=h[5],sha256=digest(b)))
        out['libc']['carriers'].append(dict(**p.pin(),all_loadable_bytes_match_extracted_elf=True,loads=checks))
    for s in libc.symbols:
        if any(s['name'].startswith(n+'#') for n in ('3GPpjQdAMTw','9rAeANT2tyE')):
            b=libc.read(s['va'],s['size']); ins=libc.dis(s['va'],s['size'])
            assert ins[-1].address+ins[-1].size==s['va']+s['size']
            out['libc']['exports'].append(dict(**s,sha256=digest(b),bytes=b.hex(),instructions=[fmt(x) for x in ins]))
    assert len(out['libc']['exports'])==2
    rel=libc.read(libc.tags[23],libc.tags[2]); slots={}
    for off in range(0,len(rel),24):
        cell,info,addend=struct.unpack_from('<QQq',rel,off)
        slots[cell]=dict(cell=f'{cell:08X}',info=f'{info:016X}',addend=addend,symbol=libc.symbols[info>>32])
    for va in (0x115810,0x115820,0x1159C0,0x1159D0):
        x=libc.dis(va,6)[0]; cell=va+x.size+x.operands[0].mem.disp
        out['libc']['imports'].append(dict(plt=f'{va:08X}',bytes=bytes(x.bytes).hex(),**slots[cell]))
    def symbol_key(image,symbol):
        nid,lib,mod=symbol['name'].split('#')
        rows=image.identities()
        library=next(x['name'] for x in rows if x['kind'].endswith('library') and x['id']==lib)
        module=next(x['name'] for x in rows if x['kind'].endswith('module') and x['id']==mod)
        return dict(nid=nid,library=library,module=module)
    out['libc']['identities']=libc.identities()
    for row in out['libc']['imports']:
        row['resolve_key']=symbol_key(libc,row['symbol'])
        assert row['resolve_key']['library']==row['resolve_key']['module']=='libkernel'
    for row in out['libc']['exports']:
        row['resolve_key']=symbol_key(libc,row)
        assert row['resolve_key']['library']==row['resolve_key']['module']=='libc'
    title=Image(ROOT/'_decomp/ps5-retail/eboot.elf')
    out['title_provider_identities']=[x for x in title.identities() if x['name'] in ('libc','libkernel')]
    rela=title.read(title.tags[23],title.tags[2]); title_slots={}
    for off in range(0,len(rela),24):
        cell,info,addend=struct.unpack_from('<QQq',rela,off)
        title_slots[cell]=dict(cell=f'{cell:08X}',info=f'{info:016X}',addend=addend,symbol=title.symbols[info>>32])
    out['title_provider_imports']=[]
    for va in (0x8F66530,0x8F66540,0x8F675D0,0x8F675F0,0x8F67600):
        x=title.dis(va,6)[0]; cell=va+x.size+x.operands[0].mem.disp
        row=dict(plt=f'{va:08X}',bytes=bytes(x.bytes).hex(),**title_slots[cell])
        row['resolve_key']=symbol_key(title,row['symbol'])
        assert row['resolve_key']['library']==row['resolve_key']['module']==('libc' if va<0x8F67000 else 'libkernel')
        out['title_provider_imports'].append(row)
    out['allocator_tables']=[]
    for base in (0xA3D90C8,0xA3D9388,0xA3D97A8,0xA3D9BC8):
        out['allocator_tables'].append(dict(address_point=f'{base:08X}',slots=[dict(offset=f'{off:X}',
            cell=f'{base+off:08X}',raw=e.read(base+off,8).hex(),relative_addend=f'{e.REL[base+off]:08X}')
            for off in (0,0x10,0x30,0xD0,0xE8)]))
    census=ROOT/'target/wk-r71-kytybound/boundary.tsv'; b=census.read_bytes()
    out['provider_census']=dict(path=str(census.relative_to(ROOT)),sha256=digest(b),
        rows=[x for x in b.decode().splitlines() if any(n in x for n in
            ('3GPpjQdAMTw','9rAeANT2tyE','188x57JYp0g','Zxa0VhQVTsk','4czppHBiriw'))],
        limitation='historical HLE-only census; missing guard means no HLE entry, not missing guest-LLE export')
    source_ranges={
        'third_party/KytyPS5/src/kernel/pthread.cpp':[(1237,1369),(970,975),(1391,1500),(1729,1754),(1809,1840),(2690,2711),(2972,3024),(4226,4230),(4264,4282),(4323,4327)],
        'third_party/KytyPS5/src/kernel/semaphore.cpp':[(72,96),(128,175),(177,269),(271,289),(313,331)],
        'third_party/KytyPS5/src/loader/runtimeLinker.cpp':[(774,787),(831,852),(1376,1379),(1464,1511),(1580,1603),(1623,1666)],
        'third_party/KytyPS5/src/libs/libKernel.cpp':[(67,67),(2002,2002),(2375,2400),(3453,3471),(3574,3585)],
        'third_party/KytyPS5/src/libs/libC.cpp':[(35,35),(834,860)],
        'third_party/KytyPS5/src/common/threads.cpp':[(283,301)],
        'tools/boot/run-kyty.ps1':[(5,21),(163,169)]}
    out['provider_sources']=[]
    for path,ranges in source_ranges.items():
        data=subprocess.check_output(['git','show',out['runtime']+':'+path],cwd=REPO)
        checkout=(REPO/path).read_bytes().replace(b'\r\n',b'\n')
        assert data.replace(b'\r\n',b'\n')==checkout,path
        lines=data.decode().splitlines()
        out['provider_sources'].append(dict(path=path,revision=out['runtime'],git_blob_sha256=digest(data),
            excerpts=[dict(first=lo,last=hi,lines=lines[lo-1:hi]) for lo,hi in ranges]))
    executable=ROOT/'target/kyty/build/kyty_emulator.exe'
    if executable.exists():
        b=executable.read_bytes(); out['available_base_executable']=dict(path=str(executable),size=len(b),sha256=digest(b),
            limitation='available file only; no build receipt or loaded-image witness binds it to the pinned source')
    out['documents']=[]
    for name in ('README.md','contracts.tsv','names.tsv','reproduce.py'):
        data=(HERE/name).read_bytes().replace(b'\r\n',b'\n')
        out['documents'].append(dict(path=name,canonical_git_lf_sha256=digest(data)))
    for name,width in [('contracts.tsv',10),('names.tsv',4)]:
        rows=list(csv.reader((HERE/name).open(encoding='utf-8',newline=''),delimiter='\t'))
        assert all(len(r)==width for r in rows),name
        out['documents'].append(dict(path=name,rows=len(rows)-1,width=width))
    out['counts']=dict(functions=len(out['functions']),references=len(refs),
        guard_windows=len(out['guard_windows']),diagnostic_windows=len(out['diagnostic_windows']),
        source_exports=len(out['sources']),missing_source_exports=len(out['missing_sources']))
    (HERE/'evidence.json').write_text(json.dumps(out,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(out['counts'],indent=2))
    from collections import Counter
    print('references by global',dict(Counter(r['target'] for r in refs)))
    print('guard windows by guard',dict(Counter(r['guard'] for r in out['guard_windows'])))
    print('all production progress/issuer gates remain false')

if __name__ == '__main__': main()
