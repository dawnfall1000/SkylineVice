"""CPU-only collector over pinned original ELF and SGD5 stages; metadata output only."""
import argparse,collections,hashlib,json,mmap,pathlib,struct,subprocess,sys,types
from decoder import decode,span,require
HERE=pathlib.Path(__file__).resolve().parent
ROOT=HERE.parents[3]
ORIGIN='ff59c7bb952d9fc5b1df2ed124e3ed07008fab9b'
ELF_HASH='8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
ARCHIVE_HASH='c580dff0b45d139e147196f571cb6c103cc824c9320b5f154a774d14e7f0e788'

def git(ref):return subprocess.check_output(['git','show',ref],cwd=ROOT)
def hits(d,tag):
    p=0
    while (p:=d.find(tag,p))!=-1:
        yield p;p+=1

def loads(d):
    require(d[:6]==b'\x7fELF\x02\x01','not ELF64LE')
    at=struct.unpack_from('<Q',d,32)[0];stride,n=struct.unpack_from('<HH',d,54)
    require(stride==56 and n<256,'unexpected phdr table')
    return [struct.unpack_from('<II6Q',d,at+i*stride) for i in range(n)]
def va_file(ph,va,n=1):
    match=[off+va-v for kind,flags,off,v,_,sz,_,_ in ph if kind==1 and v<=va<=va+n<=v+sz]
    require(len(match)==1,'VA not unambiguously file backed')
    return match[0]
def file_va(ph,o,n=1):
    match=[v+o-off for kind,flags,off,v,_,sz,_,_ in ph if kind==1 and off<=o<=o+n<=off+sz]
    require(len(match)==1,'file span not unambiguously PT_LOAD backed')
    return match[0]

def frame(d,h,c,end):
    require(h+96<=c and d[h:h+4]==b'1234','shader header stamp')
    hl,cl=struct.unpack_from('<II',d,h+64)
    require(h+hl<=c and c+cl==end and cl>=48,'declared shader lengths')
    f=end-48; require(d[f:f+8]==b'barefoot','declared footer stamp')
    version,isa,lit,meta=struct.unpack_from('<4I',d,f+16)
    m=c+((isa+15)&~15)+lit
    require(version==1 and isa>0 and c+isa<=m<=f,'footer bounds')
    if d[m:m+4]!=b'sl00':return None
    require(struct.unpack_from('<I',d,m+8)[0]==meta,'footer metadata size')
    return decode(d,m,f,h)

def elf_collect(d):
    require(hashlib.sha256(d).hexdigest()==ELF_HASH,'ELF pin changed')
    ph=loads(d);records=[];seen=set();fails=[];direct_sites=[]
    dynamic=[p for p in ph if p[0]==2]
    require(len(dynamic)==1,'missing unique PT_DYNAMIC')
    dyn=dynamic[0];tags=dict(struct.iter_unpack('<QQ',d[dyn[2]:dyn[2]+dyn[5]]))
    require(tags.get(9)==24 and tags[8]%24==0,'DT_RELA entry shape')
    rela=va_file(ph,tags[7],tags[8]);relocations={};by_addend=collections.defaultdict(list)
    for q in range(rela,rela+tags[8],24):
        slot,info,addend=struct.unpack_from('<QQq',d,q)
        if info==8:
            require(slot not in relocations,'duplicate relative relocation slot')
            relocations[slot]=(addend,q);by_addend[addend].append(slot)
    # Match the exact straight-line lea RSI, lea RDX, CALL CreateShader sequence.
    # Both LEAs are seven bytes with RIP-relative disp32; CALL target is checked.
    for kind,flags,off,va,_,sz,_,_ in ph:
        if kind!=1 or not flags&1:continue
        for rel in hits(memoryview(d)[off:off+sz].tobytes(),b'\xe8'):
            call=off+rel;cv=va+rel
            if call<off+14 or call+5>off+sz:continue
            if cv+5+struct.unpack_from('<i',d,call+1)[0]!=0x8f68ee0:continue
            if d[call-14:call-11]!=b'\x48\x8d\x35' or d[call-7:call-4]!=b'\x48\x8d\x15':continue
            hv=cv-7+struct.unpack_from('<i',d,call-11)[0]
            cva=cv+struct.unpack_from('<i',d,call-4)[0]
            if not (0xa3f0000<=hv<0xa41afd0 and 0xa41c000<=cva<0xa58f810):continue
            h=va_file(ph,hv,96);c=va_file(ph,cva)
            cl=struct.unpack_from('<I',d,h+68)[0];va_file(ph,cva,cl)
            direct_sites.append({'call_va':hex(cv),'header_file':hex(h),'code_file':hex(c)})
            try:r=frame(d,h,c,c+cl)
            except ValueError as ex:fails.append({'header':hex(h),'error':str(ex)});continue
            require(r is not None,'direct toolkit call lacks sl00')
            if r is not None:
                r.update(origin='elf_toolkit_direct_create',header_file=hex(h),header_va=hex(hv),
                         code_file=hex(c),code_va=hex(cva),create_call_va=hex(cv),
                         argument_and_call_span=span(d,call-14,call+5),header=span(d,h,h+struct.unpack_from('<I',d,h+64)[0]))
                records.append(r);seen.add(int(r['record']['range'][0],16))
    direct_by_header={int(r['header_file'],16):r for r in records}
    # Two real declared banks, independently referenced by Mprotect in 08517CA0
    # and by the direct CreateShader operands above. Walk complete header extents
    # and 256-byte-aligned code allocations; do not zip arbitrary magic hits.
    h,c=0xa3f4000,0xa420000;bank_rows=[]
    while h<0xa41efd0:
        require(d[h:h+4]==b'1234','toolkit header-array hole')
        hl,cl=struct.unpack_from('<II',d,h+64)
        require(96<=hl<=4096 and h+hl<=0xa41efd0,'toolkit header-array bound')
        file_va(ph,h,hl);file_va(ph,c,cl)
        r=frame(d,h,c,c+cl)
        require(r is not None,'toolkit metadata missing')
        if h in direct_by_header:
            require(int(direct_by_header[h]['code_file'],16)==c,'ordered banks contradict actual call operands')
            r=direct_by_header[h]
        else:
            hv,cv=file_va(ph,h),file_va(ph,c)
            pairs=[slot for slot in by_addend[hv] if slot+8 in relocations and relocations[slot+8][0]==cv]
            require(len(pairs)==1,'ordered-bank pair not corroborated by unique relocated pointer pair')
            slot=pairs[0];hq,cq=relocations[slot][1],relocations[slot+8][1]
            r.update(origin='elf_toolkit_relocated_pair',header_file=hex(h),header_va=hex(hv),
                     code_file=hex(c),code_va=hex(cv),pair_slot_va=hex(slot),
                     header_rela=span(d,hq,hq+24),code_rela=span(d,cq,cq+24),
                     pairing_authority='DT_RELA_type8_adjacent_pointer_slots_not_metadata_reader_proof')
        bank_rows.append(r);seen.add(int(r['record']['range'][0],16))
        h+=hl;last_end=c+cl;c=(last_end+255)&~255
    require(h==0xa41efd0 and last_end==0xa593810,'toolkit banks endpoint')
    require(set(direct_by_header)<=set(int(r['header_file'],16) for r in bank_rows),'direct headers lost outside bank walk')
    require(not any(d[0xa41efd0:0xa420000]),'nonzero inter-bank alignment')
    records=bank_rows
    wrappers=0
    for p in hits(d,b'sgaProg'+bytes([0])):
        try:
            hl,cl=struct.unpack_from('<II',d,p+8);h=p+16;c=h+hl;end=c+cl
            require(end<=len(d),'embedded wrapper out of file');file_va(ph,p,end-p)
            require(struct.unpack_from('<II',d,h+64)==(hl,cl),'wrapper/header lengths differ')
            r=frame(d,h,c,end);wrappers+=1
            if r is not None:
                m=int(r['record']['range'][0],16)
                require(m not in seen,'duplicate metadata span')
                r.update(origin='elf_embedded_sgaProg',wrapper=span(d,p,end),header_file=hex(h),
                         header_va=hex(file_va(ph,h,hl)),code_file=hex(c),code_va=hex(file_va(ph,c,cl)))
                records.append(r);seen.add(m)
        except (ValueError,struct.error) as ex:fails.append({'wrapper_candidate':hex(p),'error':str(ex)})
    all_sl=set(hits(d,b'sl00'));all_footer=set(hits(d,b'barefoot'))
    return records,{'elf':span(d,0,len(d)),'pt_load':[{'flags':p[1],'file':hex(p[2]),'va':hex(p[3]),'file_size':p[5]} for p in ph if p[0]==1],
                   'accepted_direct_create_records':sum(r['origin']=='elf_toolkit_direct_create' for r in records),
                   'accepted_ordered_bank_records':0,
                   'accepted_relocated_pair_records':sum(r['origin']=='elf_toolkit_relocated_pair' for r in records),
                   'direct_create_call_sites':direct_sites,
                   'dt_rela':span(d,rela,rela+tags[8]),
                   'bank_alignment':span(d,0xa41efd0,0xa420000),
                   'accepted_wrappers':wrappers,'candidate_rejections':fails,
                   'raw_sl00_hits':len(all_sl),'sl00_hits_not_owned_by_accepted_frames':[hex(p) for p in sorted(all_sl-seen)],
                   'raw_barefoot_hits':len(all_footer)}

def archive_collect(d):
    require(hashlib.sha256(d).hexdigest()==ARCHIVE_HASH,'archive pin changed')
    # Reuse the immutable full SGD5 record walk, rather than a magic-hit inventory.
    source=git(ORIGIN+':crates/sv-shader/evidence/ps27-compilation-origin/collect.py')
    mod=types.ModuleType('origin');mod.__file__=str(HERE/'origin_virtual.py');exec(source,mod.__dict__)
    original=mod.program;records=[];unknown=[];non_sl00=[]
    # Do NOT repeat prior negative codec probes. They do not determine the schema.
    mod.__dict__['codec_probe']=lambda *args: {'not_executed':'schema_recovery_not_codec_guessing'}
    def program(data,lo,hi,focused):
        result=original(data,lo,hi,focused)
        hl,cl=struct.unpack_from('<II',data,lo+8);h=lo+16;c=h+hl
        try:r=frame(data,h,c,hi)
        except ValueError as ex:unknown.append({'wrapper':hex(lo),'error':str(ex)});r=None
        if r is None and result[0][5]=='opaque_or_empty_post_literal_span':
            non_sl00.append({'wrapper_file':hex(lo),'header_file':hex(h),'code_file':hex(c),'code_end':hex(hi)})
        if r is not None:
            r.update(origin='archive_sgd5_stage',wrapper=span(data,lo,hi),header_file=hex(h),code_file=hex(c))
            records.append(r)
        return result
    mod.__dict__['program']=program
    banks=[mod.member(d,*m) for m in mod.MEMBERS]
    require(sum(sum(b['family_counts']) for b in banks)==len(records)+len(non_sl00)+len(unknown),'stage accounting mismatch')
    return records,{'archive':span(d,0,len(d)),'stage_count':sum(sum(b['family_counts']) for b in banks),
                    'banks':[{'name':b['filename'],'family_counts':b['family_counts'],'effect_count':b['effect_count']} for b in banks],
                    'decoded_records':len(records),'non_sl00_stages':non_sl00,'schema_rejections':unknown,'origin_collector_blob_sha256':hashlib.sha256(source).hexdigest()}

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--elf',type=pathlib.Path,default=pathlib.Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf'))
    ap.add_argument('--archive',type=pathlib.Path,default=pathlib.Path('F:/GTAVIPS5/shaders.rpf'))
    ap.add_argument('--bank-pseudoc',type=pathlib.Path,default=pathlib.Path('D:/SkylineVice/target/pseudoc/08/08517CA0.c'))
    ap.add_argument('--check',action='store_true');ap.add_argument('--write-receipt',action='store_true')
    args=ap.parse_args();groups=[];coverage={}
    pseudo=args.bank_pseudoc.read_bytes()
    require(hashlib.sha256(pseudo).hexdigest()=='20c12e7e71ae2c109be472ff8f596cc070f3f2005e4db4217513e483aac51928','bank-boundary decompile pin changed')
    for name,p,fn in [('elf',args.elf,elf_collect),('archive',args.archive,archive_collect)]:
        with p.open('rb') as f,mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as d:
            rows,cov=fn(d);groups+=rows;coverage[name]=cov
    profiles=collections.Counter();fieldpairs=collections.Counter()
    for r in groups:
        c=r['correlated'];profiles[(r['origin'],c['target'],c['stage_type'],c['unassigned_family_number'],c['unassigned_build_number'],c['revision_word'])]+=1
        for s in r['schemas']:
            for a,b in s['fields']:fieldpairs[(a,b)]+=1
    focus=[r for r in groups if r['origin']=='archive_sgd5_stage' and r['code_file'] in ('0x315ce99','0x48d89')]
    manifest_header='origin\theader_file\tcode_file\tsl00_start\tsl00_bytes\tsl00_sha256\tschema_end_relative\tpacked_bytes\troot_relative\tschema_count\ttarget\ttype\tfamily_number\tbuild_number\trevision\tpair_slot_va\theader_rela_file\tcode_rela_file\tcreate_call_va\n'
    manifest=manifest_header+''.join('\t'.join(map(str,[r['origin'],r['header_file'],r['code_file'],r['record']['range'][0],r['record']['bytes'],r['record']['sha256'],
              r['correlated']['table_end_relative'],r['correlated']['packed_candidate_bytes'],r['root_offset_word'],len(r['schemas']),
              r['correlated']['target'],r['correlated']['stage_type'],r['correlated']['unassigned_family_number'],
              r['correlated']['unassigned_build_number'],r['correlated']['revision_word'],
              r.get('pair_slot_va','-'),r.get('header_rela',{}).get('range',['-'])[0],
              r.get('code_rela',{}).get('range',['-'])[0],r.get('create_call_va','-')]))+'\n' for r in groups)
    manifest_bytes=manifest.encode()
    require(len(focus)==2,'missing selected focus records')
    require(next(r for r in focus if r['code_file']=='0x315ce99')['record']['sha256']=='9a00d26aa985490bb92c6bc6e3fe2ceac951ea06cde348647cea3d34dc453941','PS27 metadata pin changed')
    require(next(r for r in focus if r['code_file']=='0x48d89')['record']['sha256']=='a5d5865b5354e450ae2418dfbb3fd6d717d6e5e13530e4dc9dec9cf69dcdaf65','VS3 metadata pin changed')
    from decoder import tokens
    with args.archive.open('rb') as f,mmap.mmap(f.fileno(),0,access=mmap.ACCESS_READ) as d:
        for r in focus:
            lo,hi=(int(v,16) for v in r['opaque_middle']['range'])
            r['middle_base128_candidate_tokens']=tokens(d,lo,hi)
            for t in r['middle_base128_candidate_tokens']:
                a,b=(int(v,16) for v in t['range'])
                t['nonminimal_encoding']=(b-a)>max(1,(t['value'].bit_length()+6)//7)
    result={'schema_version':1,'shader_acceptance':False,'grammar_authority':'cross_cohort_structural_inference_not_reader_identification',
            'bank_boundary_pseudoc':{'target_relative':'pseudoc/08/08517CA0.c','sha256':hashlib.sha256(pseudo).hexdigest(),'bytes':len(pseudo)},
            'coverage':coverage,'profiles':[[*p,n] for p,n in sorted(profiles.items())],
            'schema_field_pair_cohort':[[*p,n] for p,n in sorted(fieldpairs.items())],
            'focus':focus,'embedded_examples':[r for r in groups if r['origin']=='elf_toolkit_direct_create'][:3],
            'all_record_locators':{'file':'records.tsv','count':len(groups),'sha256':hashlib.sha256(manifest_bytes).hexdigest()},
            'unclosed':['schema numeric tag/field/type meanings','packed_candidate bit grammar','opaque_middle record grammar',
                        'source_to_PC or intrinsic identity','initial v6/v7 domain and never-written consistency',
                        'PS5 derivative endpoints/order','adjust enabled/disabled/matrix/nonfinite rules'],
            'integration_pin':{'commit':subprocess.check_output(['git','rev-parse','82f1a94a^{commit}'],cwd=ROOT,text=True).strip(),
                               'mask_integration_blob_sha256':hashlib.sha256(git('82f1a94a:crates/sv-shader/evidence/ps27-derivative/MASK-INTEGRATION.md')).hexdigest()}}
    out=(json.dumps(result,indent=2,sort_keys=True)+'\n').encode();receipt=HERE/'metadata-receipt.json'
    if args.write_receipt:
        receipt.write_bytes(out);(HERE/'records.tsv').write_bytes(manifest_bytes)
    if args.check:
        require(receipt.read_bytes()==out,'receipt differs from artifact replay')
        require((HERE/'records.tsv').read_bytes()==manifest_bytes,'record manifest differs from replay')
    if args.write_receipt or args.check:
        print(json.dumps({'elf_decoded':coverage['elf']['accepted_direct_create_records']+coverage['elf']['accepted_relocated_pair_records']+coverage['elf']['accepted_wrappers'],
                          'elf_rejections':collections.Counter(r['error'] for r in coverage['elf']['candidate_rejections']),
                          'archive_rejections':collections.Counter(r['error'] for r in coverage['archive']['schema_rejections']),
                          'decoded':len(groups),'focus_count':len(focus),'receipt_sha256':hashlib.sha256(out).hexdigest(),'shader_acceptance':False},indent=2))
    else:sys.stdout.buffer.write(out)
if __name__=='__main__':main()
