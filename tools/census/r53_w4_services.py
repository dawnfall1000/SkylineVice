"""Recover retail service PLT identities and static post-group paths, without launching retail.

Run `py -3.12 .../r53_w4_services.py prep D:/SkylineVice <out>`; then pass this
script to idat -A -S with `walk <out>` on a disposable retail.i64 only.
"""
import collections
import csv
import json
from pathlib import Path
import re
import struct
import sys

ROOTS = {
    'group-return': 0x0449C70B,
    'stage-three': 0x01848C70,
    'stage-three-enter': 0x04498840,
    'regular-frame': 0x0113C130,
    'menu-ui-ordered': 0x031B6BA0,
    'pad-update': 0x084123B0,
    'mode-two-startup': 0x06F525F0,
    'platform-user-init-candidate': 0x041987F0,
    'app-content-init-candidate': 0x06F65AA0,
    'save-init-candidate': 0x0449FFC0,
    'platform-user-pump-candidate': 0x085AEF50,
    'trophy-startup-candidate': 0x082D9420,
    'trophy-registration-candidate': 0x085C1A80,
    'message-open-candidate': 0x082EB610,
    'message-poll-candidate': 0x085C04B0,
    'save-dialog-open-candidate': 0x065695C0,
    'save-dialog-poll-candidate': 0x085C06E0,
    'sign-in-open-candidate': 0x085C5880,
    'sign-in-poll-candidate': 0x085C1050,
    'save-mount-candidate': 0x06574290,
}
PROVIDER_SOURCE = {'libSceAppContentUtil': 'libSceAppContent', 'libSceSaveDataDialog': 'libSceSaveDataDialog.native', 'libSceAvPlayer_native': 'libSceAvPlayer.native'}
SERVICE = re.compile(r'^libSce(?:UserService|SaveData|Np|AppContent|.*Dialog(?:\.native)?\.prx|Trophy|SystemService|Pad|Net|Http|Ssl|VideoOut|Audio|Ajm|AvPlayer|Sysmodule|PlayGo|Rtc|Ime|GameLive|Remoteplay|Share|Login|Invite|Random|Mouse|Keyboard|Content|TextToSpeech|Voice|Acm)', re.I)


def elf_imports(path):
    import mmap
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        phoff, = struct.unpack_from('<Q', data, 32)
        size, count = struct.unpack_from('<HH', data, 54)
        ph = [struct.unpack_from('<II6Q', data, phoff + i*size) for i in range(count)]
        def offset(va):
            return next(va-vaddr+raw for kind, _, raw, vaddr, _, length, _, _ in ph if kind==1 and vaddr <= va < vaddr + length)
        d = next(p for p in ph if p[0]==2)
        entries = list(struct.iter_unpack('<QQ',data[d[2]:d[2]+d[5]]))
        tags = dict(entries)
        strings = offset(tags[5])
        syms = offset(tags[6])
        def string(idx):
            p = strings+idx
            return data[p:data.find(b'\0',p)].decode('ascii')
        modules = {v >> 48:string(v & 0xFFFFFFFF) for k,v in entries if k==0x61000045}
        alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+-'
        def index(text):
            ans = 0
            for c in text:
                ans = 64*ans+alphabet.index(c)
            return ans
        # Read each real PLT instruction; do not assume relinker strict mode
        # included the import or that a native runtime import is in COFF .idata.
        code = next(p for p in ph if p[0]==1 and p[3]==0)
        start = 0x08F66480
        slots = collections.defaultdict(list)
        for va in range(start, code[5]-6, 16):
            pos=offset(va)
            if data[pos:pos+2] == b'\xff\x25':
                slots[va+6+struct.unpack_from('<i',data,pos+2)[0]].append(va)
        for tag, leng in ((23,2),(7,8)):
            off = offset(tags[tag]); length = tags[leng]
            for site, info, _ in struct.iter_unpack('<QQq', data[off:off+length]):
                sym = info>>32
                if not sym or (info & 0xFFFFFFFF) not in (6,7):
                    continue
                token = string(struct.unpack_from('<I',data,syms+sym*24)[0])
                p = token.split('#')
                if len(p)!=3:
                    continue
                yield token, modules.get(index(p[2]),''), site, slots[site], info & 0xFFFFFFFF



def table(path, fields, rows):
    with path.open('w', newline='', encoding='utf-8') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(fields)
        w.writerows(rows)


def prep(base, out):
    sys.path.insert(0, str(base / 'external/AnyPS5/tools'))
    sys.dont_write_bytecode = True
    from nid_names import compute_nid
    registry = json.loads((base / 'target/ps5-boot-current/retail.registry.json').read_text(encoding='utf-8-sig'))
    resolved = {(r['nid'], int(r['targetOffset'],16)):r for r in registry}
    original = list(elf_imports(base/'_decomp/ps5-retail/eboot.elf'))
    modules = {p:resolved[t,s]['library'] for t,p,s,_,_ in original if (t,s) in resolved and resolved[t,s]['library']}
    def provider_name(token, module, slot):
        if (token,slot) in resolved and resolved[token,slot]['library']:
            return resolved[token,slot]['library']
        if module in modules:
            return modules[module]
        if module.endswith('.prx'):
            return module
        return module.replace('_native','.native')+'.prx'
    imports_raw = [(t,provider_name(t,p,s),s,sites,k) for t,p,s,sites,k in original]
    imports_raw = [row for row in imports_raw if SERVICE.match(row[1])]
    prx = base / 'external/AnyPS5/core/libs/prx'
    want = {p[:-4] for _,p,_,_,_ in imports_raw}
    names = collections.defaultdict(set)
    kyty = collections.defaultdict(set)
    for path in (base / '_ref/KytyPS5/src/libs').rglob('*.cpp'):
        txt = path.read_text(encoding='utf-8', errors='replace')
        for m in re.finditer(r'LIB_FUNC\s*\(\s*"([A-Za-z0-9+\-/]{11})"\s*,\s*([\w:]+)', txt):
            kyty[m[1]].add(f'{path.name}:{txt.count(chr(10), 0, m.start())+1}:{m[2]}')
    for provider in sorted(want):
        folder = prx / PROVIDER_SOURCE.get(provider,provider)
        if not folder.is_dir() and provider.endswith('.native'):
            folder = prx / provider.removesuffix('.native')
        for path in sorted(folder.rglob('*')):
            if path.suffix not in ('.cpp', '.hpp', '.h') or 'tests' in path.parts:
                continue
            for no, line in enumerate(path.read_text(encoding='utf-8', errors='replace').splitlines(), 1):
                for name in set(re.findall(r'\b(sce[A-Z]\w*)\b', line)):
                    names[provider, compute_nid(name.removesuffix('_nid_postfix').removesuffix('_nid_no_patch'))].add((name, f'{path.relative_to(prx).as_posix()}:{no}'))
    imports = []
    for token,module,got,plt,kind in imports_raw:
        provider=module[:-4]
        row=resolved.get((token,got))
        if row:
            assert set(int(x,16) for x in row['callSites']) <= set(plt) or kind != 7, (token,plt,row)
        nid = token.split('#')[0]
        hits = sorted(names.get((provider, nid), []), key=lambda h: (not re.search('/(?:[^/]*Export[^/]*|[^/]*Src)\\.cpp:',h[1]), h[1]))
        imports.append(dict(provider=provider,nid=nid,symbol=hits[0][0] if hits else '',source=';'.join(p for _,p in hits[:10]),kyty=';'.join(sorted(kyty[nid])),plt=plt,got=got,reloc=kind,registry=row['library'] if row else 'not in relink registry'))
    (out / 'service-imports.json').write_text(json.dumps(imports, indent=2)+'\n', encoding='utf-8')
    print(len(imports), 'ELF relocation entries', len(want), 'providers', sum(bool(x['symbol']) for x in imports), 'named', sum(x['registry']=='not in relink registry' for x in imports), 'absent from relink registry')


def walk(out):
    import ida_auto, ida_funcs, ida_gdl, ida_hexrays, ida_loader, ida_pro, idautils, idc
    assert Path(idc.get_idb_path()).parent.name == 'w4'
    ida_auto.auto_wait()
    try:
        imports=json.loads((out/'service-imports.json').read_text(encoding='utf-8'))
        plts={va:r for r in imports for va in r['plt']}
        sites={}
        for va, imp in [(va,r) for va,r in plts.items()] + [(r['got'],r) for r in imports]:
            for x in idautils.XrefsTo(va):
                site=x.frm
                if site in plts or idc.print_insn_mnem(site) not in ('call','jmp'):
                    continue
                if va in plts and not x.iscode:
                    continue
                fn=ida_funcs.get_func(site)
                if fn:
                    sites[site]=(fn.start_ea,va,imp)
        # Compute a minimum reverse distance for each independent service caller and each root.
        from functools import lru_cache
        @lru_cache(None)
        def parents(fn):
            ans=[]
            for site in idautils.CodeRefsTo(fn, 0):
                if idc.print_insn_mnem(site) not in ('call','jmp'):
                    continue
                f=ida_funcs.get_func(site)
                if f and f.start_ea != fn:
                    ans.append((f.start_ea,site))
            return tuple(sorted(set(ans)))
        root_info={}
        for name, va in ROOTS.items():
            fn=ida_funcs.get_func(va)
            if not fn:
                print('missing root',name,hex(va)); continue
            blocks=list(ida_gdl.FlowChart(fn))
            b=next((x for x in blocks if x.start_ea<=va<x.end_ea),None)
            pending=[b] if b else []
            covered={}
            while pending:
                x=pending.pop()
                if x.start_ea in covered:
                    continue
                covered[x.start_ea]=(max(x.start_ea,va) if b.start_ea==x.start_ea else x.start_ea,x.end_ea)
                pending.extend(x.succs())
            root_info[name]=(fn.start_ea, list(covered.values()))
        def allowed(name, site):
            return any(a<=site<b for a,b in root_info[name][1])
        used=set()
        rows=[]
        grouped=collections.defaultdict(list)
        for site,(fn,va,imp) in sorted(sites.items()):
            grouped[fn].append((site,va,imp))
        for fn, leaves in grouped.items():
            # Path tuples proceed toward the service caller. Require the exact root CFG
            # continuation, not a numerically later address on an unrelated block.
            q=collections.deque([(fn,())]); visited={fn}; found={}
            while q and len(found)<len(root_info):
                target,path=q.popleft()
                if len(path)>=16:
                    continue
                for parent,pc in parents(target):
                    chain=((pc,target),)+path
                    for name,(root,_) in root_info.items():
                        if root==parent and allowed(name,pc) and name not in found:
                            found[name]=chain
                    if parent not in visited:
                        visited.add(parent); q.append((parent,chain))
            for site,va,imp in leaves:
                route=found.copy()
                for name,(root,_) in root_info.items():
                    if root==fn and allowed(name,site):
                        route[name]=()
                for root in sorted(route) or ['']:
                    path=route.get(root,())
                    if root:
                        used.add(fn)
                    rows.append((f'{site:08X}',f'{fn:08X}',idc.get_func_name(fn),idc.print_insn_mnem(site),f'{va:08X}',imp['nid'],imp['provider'],imp['symbol'] or idc.get_name(va),root,len(path) if root else '', ' -> '.join(f'{pc:08X}>{t:08X}' for pc,t in path),imp['source'],imp['kyty'],imp['registry']))
        table(out/'service-sites.tsv', 'site_elf function function_name insn boundary nid provider symbol root hops root_edges provider_source kyty_nid relink_registry'.split(), rows)
        print('service xrefs', len(sites), 'qualified caller functions',len(used), 'rows',len(rows))
        with (out/'service-callers.txt').open('w',encoding='utf-8') as f:
            for fn in sorted(used|{0x040C1BE0,0x06F68330,0x0411B0F0,0x084123B0,0x01848C70}):
                f.write(f'\n{fn:08X} {idc.get_func_name(fn)}\n')
                try:
                    f.write(str(ida_hexrays.decompile(fn)))
                except Exception as e:
                    f.write(f'\n{e}\n')
    finally:
        ida_loader.set_database_flag(ida_loader.DBFL_KILL)
        ida_pro.qexit(0)


def receipt(base, out):
    import mmap
    import capstone
    import pefile
    from contextlib import ExitStack
    with (out/'service-sites.tsv').open(encoding='utf-8', newline='') as f:
        calls = list(csv.DictReader(f, delimiter='\t'))
    # Native providers are bound by the generated guest loader, not COFF .idata.
    exports = collections.defaultdict(list)
    stock = base/'target/ps5-boot-current'
    integ = base/'target/wk-integ-r21'
    for prx in sorted((integ/'libs').glob('*.prx')):
        if not SERVICE.match(prx.name):
            continue
        p = pefile.PE(str(prx), fast_load=True)
        p.parse_data_directories(directories=[0])
        for exp in getattr(getattr(p,'DIRECTORY_ENTRY_EXPORT',None),'symbols',()):
            if exp.name:
                exports[exp.name.decode('ascii',errors='replace')].append(prx.name)
        p.close()
    fieldnames = list(calls[0]) + ['original_bytes','stock_pe_bytes','staged_pe_bytes','boundary_stock_pe_bytes','boundary_staged_pe_bytes','staged_nid_exports','byte_check']
    dis=capstone.Cs(capstone.CS_ARCH_X86,capstone.CS_MODE_64)
    dis.detail=True
    with ExitStack() as stack:
        def mapped(path):
            f=stack.enter_context(path.open('rb'))
            return stack.enter_context(mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ))
        elf, pe, stage = (mapped(p) for p in (base/'_decomp/ps5-retail/eboot.elf', stock/'retail.exe', integ/'retail.exe'))
        def pe_off(pe_data,va):
            at=struct.unpack_from('<I',pe_data,0x3c)[0]
            count, optional = struct.unpack_from('<H12xH',pe_data,at+6)
            pos=at+24+optional
            rva=va+0x10000
            for i in range(count):
                _, begin, size, offset=struct.unpack_from('<4I',pe_data,pos+40*i+8)
                if begin <= rva < begin+size:
                    return offset+rva-begin
            raise ValueError(f'not file-backed: {rva:08X}')
        results=[]
        for r in calls:
            site=int(r['site_elf'],16); boundary=int(r['boundary'],16)
            ins=next(dis.disasm(elf[site+0x4000:site+0x4010],site,count=1))
            op=ins.operands[0]
            verified=(op.type==capstone.x86.X86_OP_IMM and op.imm==boundary) or (op.type==capstone.x86.X86_OP_MEM and op.mem.base==capstone.x86.X86_REG_RIP and ins.address+ins.size+op.mem.disp==boundary)
            p=pe_off(pe,site); s=pe_off(stage,site); pb=pe_off(pe,boundary); sb=pe_off(stage,boundary)
            results.append([r[col] for col in calls[0]] + [ins.bytes.hex(),pe[p:p+ins.size].hex(),stage[s:s+ins.size].hex(),pe[pb:pb+6].hex(),stage[sb:sb+6].hex(),';'.join(exports[r['nid']]), 'target-confirmed' if verified and ins.mnemonic==r['insn'] else 'check-xref'])
    table(out/'service-sites-verified.tsv',fieldnames,results)
    print(len(results),'path rows;', len({row[0] for row in results}),'unique sites;', collections.Counter(row[-1] for row in results))


if __name__ == '__main__':
    try:
        import idc
    except ImportError:
        idc = None
    args = idc.ARGV if idc is not None else sys.argv
    if args[1] == 'prep':
        prep(Path(args[2]), Path(args[3]))
    elif args[1] == 'walk':
        walk(Path(args[2]))
    elif args[1] == 'receipt':
        receipt(Path(args[2]), Path(args[3]))
    else:
        raise SystemExit('expected prep, walk, or receipt')
