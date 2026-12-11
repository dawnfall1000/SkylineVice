"""Read-only ELF/selected-SGD5 evidence extractor, not title/test execution.

Default verifies committed evidence; --write generates only this owned directory.
No shader code/payload is exported: retained stage identities are hashes/metadata.
"""
from pathlib import Path
import argparse
import bisect
import csv
import hashlib
import importlib.util
import io
import json
import struct
import sys
from typing import Any

sys.dont_write_bytecode = True
BASE = 'ad41f54bd6963b2787b418fe6395796be947c1e5'
RUNTIME = '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
MEMBER_SHA = 'e2d6d8bb53391c4c4586fd51072db59d0a9f10f4cee0b7931429d1073d7d2ce9'
FIELDS = 'owner site receiver operation publication last_cpu_use writer_exclusion native_interface evidence proof_limit'.split()
CONTRACTS = [
('type3-constructor','0653C840','factory09ED2D08; owner in RCX','allocate30; type3/+14=-1; +1C=-1; dirty24=0; source28=0','constructor publication through0117F2F0','extension deleting slot8','before attachment and extension writes','create_typed_extension(Type3,actual_outer)','0653C888..0653C8B3; RELA09ED2D08','constructor is source identity, not proof selected shader reads'),
('type3-refresh','065426C0','dirty24==1 and source28!=0','queue old>>4; invalidate; pop; publish slot<<4; pack16 float3/zero rows','ID store06542788 precedes unlock, shift and256byte fill','last source+28 read0654292F','writer before dirty/ID read and pool lock','publish_typed_range(Type3,word,slot,initialized256)','065426C0..06542959','pool availability failure clearsdirty; do not make a blanket successful publication'),
('type3-delete-raw','06542640','actual ext+1C u32; sentinelFFFFFFFF','enqueue ORIGINAL word with no shift; enqueue separate typedliveID; free30','queue payload0654266C; typedlive065426A4','before extension free tail065426AE','inherit deleting writer before pool/queue locks','enqueue_pool_return(Type3,DeleteRaw,stored_word)','06542640..065426AE; A1BD1B0','not a normalized slot or native generation; no proved zero-only domain'),
('type3-nondeleting','065425C0','same constructor-matched extension','enqueue raw+1C; replacevptr; separate typedliveID; no shellfree','raw queue before vptr/base fields','original return registers','inherit source writer','enqueue_pool_return(Type3,DestroyRaw,stored_word)','065425C0..06542633; A1BD1A8','same raw discrepancy; do not substitute deleting wrapper'),
('type3-return','002A5920','selected signed queueword r; poolC032188','return address B+stride*signextend32(r); writehead,next; freecount++; scrubqueue=-1','underC02F250 after3bankrotate','queuecell scrub002A59D7','writer before rotate/list lock','apply_cpu_pool_return(PoolPublication,origin,r)','002A59BA..002A59D7','NO bounds/generation/allocated test; CPU return is not native resource retirement'),
('type3-binding','00925250','semantic64D513E0; actualC032188+10','bind whole configured byte extent at stride16','source-initialized slots carry separate receipts','native draw completion for selected reads','capture backing/content under same writer epoch','acquire_typed_binding(Type3,semantic,stage_access)','03DF1290;00925250;009252B0','shared binding alone is not live shader access or initialized full pool'),
('type6-index','014435C0','ext+40 source; u32+3C count','invalidate+1C/+20; model gates; XADD cursor; copy2*n only if2*u32(old+n)<I','store+20 only after memcpy01443655','raw source copied before writer release','before invalidation and cursoradvance','publish_scratch(IndexU16,bank,old,n,UploadReceipt)','01443625..0144365D','failed reservation still consumes cursor; index values not proven bounded by this extension record count'),
('type6-record','014435C0','ext+30 source; u32+2C count','XADD cursor; copy28*n only if28*u32(old+n)<W','store+1C only after memcpy014436AB','raw source copied before writer release','same transaction as index reservation; no global rollback','publish_scratch(Record28,bank,old,n,UploadReceipt)','01443661..014436B0','index copy may succeed while record fails; retain partial receipt'),
('type6-binding','009252F0','47FCC77D record andCBF6A2BD index semantics','record stride28; index2-byte typed view; whole scratch extents','both actual bank base publications acquired coherently','recording/completion lease last use','rotation and selected capture same CPU source domain','acquire_scratch_bindings(bank_publication,access)','03DF1360;009252F0;002A5880','unknown index targets prevent shrinking protection to own record interval'),
('type10-pack','065358F0','count+124; CPU rows+128 stride1F8; rowdirty+1F0','old/3 retire; allocate; publish3*slot; copy3x100 into300','ID before bytes; cleardirty last','final source store/copy through06535A7C','writer before dirty/ID and pool lock','publish_typed_range(Type10,row,slot,initialized300)','0653591F..06535A95','full CPU row504bytes is NOT the uploaded300byte result'),
('type10-binding','00925280','1DA5EFE3; BF71B98+10','bind configured extent stride100','exact three elements per successful packedslot','completion leases protect content','capture with actual typed extension and backing publication','acquire_typed_binding(Type10,semantic,stage_access)','03DF0FF0;00925280','no claim common descriptor proves live reads'),
('type18-pack','0653C3A0','ext+228bit1; source+22C','old+BC retire; pop; publish slot; unlock; memcpy500; clearbit1','0653C440 ID is not readiness','memcpy0653C45A completion','writer before dirty/oldID/lock','publish_typed_range(Type18,slot,initialized1280)','0653C3A0..0653C486','1280byte typed backing distinct from192byte reserve pool'),
('type18-binding','00925400','C77B9D70; C02EF88+10','bind configured extent; R8 stride=C02EFA0=500hex','same actual pool/content publication','native completion separate from CPU3bankreturn','source admission and native content lease','acquire_typed_binding(Type18,semantic,stage_access)','00925400..00925429;038D7670','pseudoC omittedR8; preserve1280byte stride'),
('reserve-config','038D7790','separateC02F008; defaultC02F010','pool strideC0; cfg64,64,96,32; reserve counts2,2,3,1; zero240 default','counts andcfg published038D78A3/AB','backing destroy independently05B9B410','writer before pool/config/default replacement','publish_reserve_pool_and_default','09AC2910;038D77F0;038D783B..038D78AB','default576bytes is independent resource, not a reserve row'),
('reserve-single-writer','03722C70','group0..3 orgroup4..7 alternate channel; lane byte','admit group/lane; whole groupreserve; zero eachC0 before selected packed update','groupcount precedes ID fill underC02EFD0','last packedword/wordwrite','writer before flags/count/resource reads; lock nested','update_reserve_channels(actual_extension,group,lane)','03722C70..03723412','scalar original float/clamp/packing remains source-authoritative; no boolean simplification'),
('reserve-vector-writer','0460B6E0','constructor/type12hex extension frommodel chain;32byte input rows','wholegroupreserve/zero; quantize four channels and pair bytes','same2/2/3/1 groupcount and slot publication','last input row processed','admission before indirect model/extension lookup','update_reserve_vector_rows(actual_source)','0460B6E0..0460BC4F','model/resource pointers need real source admission, not copied pointer list'),
('reserve-pair-writer','0460BE10','same model-chain type12hex;32byte rows','mark+227bit7; wholegroupreserve/zero; write two bytes at80+2*(lane&1F) inIDs[lane>>5]','count0460BFCA precedes slotIDs and bytes','last rowflag bit8','admit BEFORE chain/flag read0460BE21','update_reserve_pair_rows(actual_source)','0460BE10..0460C0AB','additional positive writer absent previous source-splits list; missing pseudoc resolved fromFDE'),
('reserve-frame-copy','014A8070','extension1DC+10*g IDs/count; packet16*g','if count!=0 allocate6*cfg; copy128*n at0 then64*n at4*cfg; nullbacking copieszeros','header sizes before allocation/data; no nonzero meansready','allC0 bytes per row copied before source return','writer protects group/IDs/backing until ownedbytes complete','capture_reserve_packets(extension,FrameArenaPublication)','014A8070..014A8518','initialized FULL advertised span only with proven n=cfg/32; arbitrarypartialn leavesholes'),
('reserve-copy-retire-order','06371200','outer+880 packet; actual type18 extension','copy014A8070@063720CB BEFORE0653C490@063720DA','outer packet owns CPU arena bytes, not reserveIDs','final reserve read in014A8070','outer writer inherited through bothcalls; retainpacket before groupreset','capture_then_queue_reserve_returns','06372098..06372125','returnID never substitutes for framepacket native content receipt'),
('reserve-packet-select','00147360','outer+5C0 drawrow; u8row+60 selects16bytepacket','nonnullpacket AND advertisedcount!=0 binds semantic2737F80B stride4; else independentdefault','same packet pointer/count/initializedspans snapshot','transient upload/recording retention, not poolreturn','capture selected drawrow andpacket under same writer domain','acquire_reserve_packet_binding(draw_row,PacketReceipt)','001479B0..00147C44;0299F970','selector value not constrained here; do not silently clamp to0..3'),
('reserve-explicit-bind','0653C670','RDI points packet{ptr,count@8,cfg@C}','nonnull+count -> transient bind4*count atstride4; otherwise C02F010 default','selected packet published before this consumer','native frame upload retirement','same capture; no rendererTLS reproduction','bind_owned_packet_or_default','0653C670..0653C741','real additional sink; not only00147360'),
('reserve-other-copies','0636D7E0','same ext group0; actual outer+750 packet','copy firstgroup into independentframepacket','full128+64 split; allocation header','rawsource done at0636E461','include alongside ordinary outer+880 path','capture_reserve_group0(Variant750)','0636E369..0636E491;063543ED','constructorA34C8C0 pairsupdate+10 andbind+30; native frame content completion still required'),
('reserve-other-copies','063701A0','same ext group0; actual outer+908 packet','copy firstgroup into independentframepacket','full128+64 split; allocation header','rawsource done at0637074D','include alongside ordinary outer+880 path','capture_reserve_group0(Variant908)','06370652..0637077D;0636E9C8','constructorA38C928 pairsupdate+10 andbind+30; native frame content completion still required'),
('instance48','00351970','outer+C0; BF8F640/E639E18; typed extension liveIDs','refresh dirty+20; copy via getter+30; publish instance48ID','typed extension before instance48 pointer/ID','outer+C0 draw reader003E86F9','source admission before initial IDs/refdrops and copy','capture_instance48_and_typed_publications','00353AA5;00353C72;003E86F9;00924760','instance48, typedliveID storage and resource pool indices are distinct domains'),
('selected-stage-access','0299F970','six actual semantic keys and selectedSGD5 side blocks','pin ped_standard_muv pass0/pass24 anddefault_spec_inst pass0','tableA entries are descriptor declarations, qword offsets','actual selectedISA read/store frontier still required','conservative read lease until accessproof; unknown is notnoaccess','join_selected_access(StageIdentity,Semantic,ContentReceipt)','selected_sgd in evidence.json','no shader liveness or exact dynamic resource footprint claimed; production gateCLOSED'),
]
FUNCTIONS = '''0653C840 065426C0 065425C0 06542640 0655ADC0 002A5920 03DF1290 037C9230 037C93E0
00925250 009252B0 014435C0 009252F0 03DF1360 002A5880 0652BE80 065358F0 00925280 03DF0FF0
0653C3A0 00925400 038D7570 037C9790 038D7790 03722C70 0460B6E0 0460BE10 014A8070
06371200 0653C490 023F9F60 00A6B540 00147360 0299F970 0653C670 0636D7E0 063701A0
00351970 003E85D0 00924760 002A5430 011BCBE0 0117F2F0 0092EC40
01180F50 06354370 0636E880 0091CF40 014BEC20'''.split()
SITES = '''0653C888 0653C8A8 065426C0 065426F6 06542788 06542790 0654294B
065425C0 06542640 0654266C 065426A4 002A59BA 002A59CB 002A59D7
01443628 0144363F 01443655 01443666 01443683 014436AB
0653596A 065359DB 06535A7C 0653C440 0653C45A 00925407
038D77F0 038D7809 038D789C 038D78A3 038D78AB 0460BFCA 0460BFFD 0460C031
014A80FD 014A815B 014A8185 014A81A2 014A8238 014A832A 014A8418
063720CB 063720DA 063720F8 06372111 001479B7 001479BF 001479D8 001479F5 00147A36 00147BBF
0653C71B 0653C734 0636E369 0636E3D7 06370652 063706C3 00353AA5 00353C72 003E86F9 011BCDBA
01182201 011823B3 06354392 063543C9 063543ED 0636E8A2 0636E8D9 0636E9C8 0091D330'''.split()
NAMES = {
'065426C0':'RefreshType3PackedFloat3ResourceSlot',
'06542640':'DeleteType3ExtensionQueuingUnshiftedResourceWord',
'002A5920':'RotateType3RetireBankAndReturnSignedSlots',
'014A8070':'CopyFourType18ReserveGroupsIntoFramePackets',
'0460BE10':'UpdateType18ReservePairedChannelsFromRows',
'0653C670':'BindType18FramePacketOrIndependentZeroDefault',
}
SEMANTICS = {0x64D513E0:'type3',0x1DA5EFE3:'type10',0x47FCC77D:'type6-record',
             0xCBF6A2BD:'type6-index',0xC77B9D70:'type18',0x2737F80B:'reserve-packet'}
SELECTED = [('ped_standard_muv',0),('ped_standard_muv',24),('default_spec_inst',0)]


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f'Cannot load evidence helper {path}')
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def table(fields, rows):
    stream = io.StringIO(newline='')
    w = csv.writer(stream, delimiter='\t', lineterminator='\n')
    w.writerow(fields)
    for row in rows:
        assert len(row) == len(fields)
        w.writerow(row)
    return stream.getvalue()


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--write', action='store_true')
    p.add_argument('--archive', type=Path, default=Path('D:/SkylineVice/target/shader-cache/r380/shaders.rpf'))
    args = p.parse_args()
    out = Path(__file__).resolve().parent
    repo = out.parents[2]
    elf = load_module('typed_retire_elf', repo/'tools/census/r52_u4/elf.py')
    assert hashlib.sha256(elf.m).hexdigest() == SHA, 'wrong original ELF'
    eh = next(h for h in elf.PH if h[0] == 0x6474E550)
    va, offset = eh[3], eh[2]
    assert elf.m[offset:offset+4] == b'\x01\x1b\x03\x3b'
    fdes = {}
    for i in range(struct.unpack_from('<I', elf.m, offset+8)[0]):
        pc, rel = struct.unpack_from('<ii', elf.m, offset+12+8*i)
        fde, start = va+rel, va+pc
        begin, size = struct.unpack('<iI', elf.read(fde+8, 8))
        assert fde+8+begin == start
        fdes[start] = start+size
    starts = sorted(fdes)
    cache = {}

    def containing(site):
        a = starts[bisect.bisect_right(starts, site)-1]
        b = fdes[a]
        assert a <= site < b
        if a not in cache:
            cache[a] = list(elf.cs.disasm(elf.read(a,b-a), a))
        return a,b,cache[a]

    result: dict[str, Any] = dict(kind='static-world-typed-retire-access', baseline=BASE, runtime=RUNTIME,
        elf_sha256=SHA, runtime_observed=False, universal_stock_exclusion_proved=False,
        production_gate=False, selected_shader_access_closed=False,
        type3_zero_only_or_normalized_domain_proved=False,
        type3_operation_specific_raw_input_closed=True,
        native_receipt_api_implemented=False, canonical_names_applied=False,
        gate='CLOSED: selected ISA/access joins, category source and native receipt lifetimes remain required',
        canonical_text_scope='LF-normalized Git bytes; raw source binaries independently pinned',
        extractor_canonical_sha256=hashlib.sha256(Path(__file__).read_bytes().replace(b'\r\n',b'\n')).hexdigest(),
        functions=[],spans=[],relocations=[],source_files=[],missing_sources=[])
    for atext in FUNCTIONS:
        a = int(atext,16)
        start,end,ins = containing(a)
        assert start == a, f'{atext} not FDE start'
        data = elf.read(a,end-a)
        assert ins[-1].address+ins[-1].size == end, f'incomplete linear decode {atext}'
        result['functions'].append(dict(start=atext,end=f'{end:08X}',sha256=hashlib.sha256(data).hexdigest(),
            bytes=data.hex(),instructions=[elf.fmt(x) for x in ins],
            limit='static linear original-FDE decode; not observed CFG execution or trampoline authorization'))
        source = Path('D:/SkylineVice/target/pseudoc')/atext[:2]/(atext+'.c')
        if source.exists():
            result['source_files'].append(dict(path=str(source),sha256=hashlib.sha256(source.read_bytes()).hexdigest()))
        else:
            result['missing_sources'].append(str(source))
    for text in SITES:
        site=int(text,16)
        a,b,ins=containing(site)
        k=next((k for k,x in enumerate(ins) if x.address==site),None)
        assert k is not None, f'not instruction-aligned: {text}'
        part=ins[max(0,k-2):k+5]
        lo,hi=part[0].address,part[-1].address+part[-1].size
        result['spans'].append(dict(site=text,function=f'{a:08X}',start=f'{lo:08X}',end=f'{hi:08X}',
            bytes=elf.read(lo,hi-lo).hex(),instructions=[elf.fmt(x) for x in part]))
    for cell,target in [(0x09ED2D08,0x0653C840),(0x0A1BD1A8,0x065425C0),
                        (0x0A1BD1B0,0x06542640),(0x0A1BD1C8,0x065426C0),(0x0A1BD1D8,0x0655ADC0),
                        (0x0A34C8D0,0x0636D7E0),(0x0A34C8F0,0x06354370),
                        (0x0A38C938,0x063701A0),(0x0A38C958,0x0636E880)]:
        assert elf.q(cell)==target
        result['relocations'].append(dict(cell=f'{cell:08X}',target=f'{target:08X}'))
    assertions=[(0x065426F6,'shr','eax, 4'),(0x06542790,'shl','dword ptr [rbx + 0x1c], 4'),
        (0x0654266C,'mov','dword ptr [rsi + rcx*4 + 0x28], eax'),
        (0x002A59BA,'movsxd','r8, dword ptr [rcx + rsi]'),
        (0x002A59BE,'imul','r8, qword ptr [rdx + 0x28]'),
        (0x063720CB,'call','0x14a8070'),(0x063720DA,'call','0x653c490'),
        (0x0144363F,'jae','0x1443661'),(0x01443683,'jae','0x14436b4')]
    for addr,mnemonic,ops in assertions:
        _,_,items=containing(addr)
        item=next(i for i in items if i.address==addr)
        assert (item.mnemonic,item.op_str)==(mnemonic,ops)
    cfg=struct.unpack('<4i',elf.read(0x09AC2910,16))
    assert cfg == (64,64,96,32)
    counts=(2,2,3,1)
    result['packet_layouts']=[]
    for g,(c,n) in enumerate(zip(cfg,counts)):
        assert 32*n==c
        assert 128*n==4*c
        assert 4*c+64*n==6*c
        result['packet_layouts'].append(dict(group=g,extension_ids=f'{0x1dc+16*g:X}',
            cfg=c,reserved_rows=n,advertised_dwords=c+c//2,bytes=6*c,
            initialized_intervals=[[0,128*n],[4*c,4*c+64*n]],
            domain='zero count -> null packet; positive whole-group reservation initialized before channel updates',
            limit='relationship proved for original configured counts, not arbitrary corrupt/foreign group count'))
    result['type3_raw_return'] = dict(
        source='u32 ext+1C sampled at the exact operation, sentinel FFFFFFFF omitted',
        refresh_queue='logical_u32(word)>>4',delete_queue='original_u32(word)',
        cpu_return_address='pool.base + pool.stride * signextend_i32(queue_word)',
        native_retire_identity='NOT queue_word: existing actual backing/content publication and acquired range lease',
        normalize_allowed=False,zero_only_proved=False,
        pool_legal_slot_condition='0 <= signextend_i32(queue_word) < actual pool capacity; original callback does not check',
        producer_example='under successful unwrapped slot j: storedword=u32(j<<4); delete targets16*j, refresh targetsj',
        inference_limit='a source-CFG possible nonzero allocation is not an observed title delete, nor a proof of loaded configuration')
    # Reuse the repository parser for three explicitly selected, valid side-record joins.
    # Do NOT census/ignore malformed unselected records or call table membership ISA liveness.
    parser=load_module('typed_retire_passslots', repo/'tools/census/r55_n1_pass_slots.py')
    with args.archive.open('rb') as f:
        f.seek(parser.MEMBER[0]); data=f.read(parser.MEMBER[1])
    assert hashlib.sha256(data).hexdigest()==MEMBER_SHA, 'selected local member changed'
    stages,effects=parser.parse(data)
    # Retain exact stage payload/metadata identities without writing shader payloads.
    reader=parser.Cur(data,0); assert data[reader.take(4):4]==b'SGD5';reader.take(8)
    for _ in range(reader.u32()):reader.sized()
    reader.sized()
    stage_records=[]
    for family in range(6):
        fam=[]
        for ordinal in range(reader.u32()):
            name=reader.name();reader.take(1);lo,hi=reader.sized();extra=reader.take(8)
            meta=reader.take(0x90);reader.sized()
            fam.append(dict(name=name,family=family,ordinal=ordinal,carrier_start=lo,carrier_bytes=hi-lo,
                carrier_sha256=hashlib.sha256(data[lo:hi]).hexdigest(),
                metadata_start=meta,metadata_sha256=hashlib.sha256(data[meta:meta+0x90]).hexdigest(),
                layout_word=f'{struct.unpack_from("<Q",data,meta+8)[0]:016X}'))
        stage_records.append(fam)
    selected_sgd: dict[str, Any] = dict(archive=str(args.archive),member_offset=parser.MEMBER[0],member_bytes=len(data),
        member_sha256=MEMBER_SHA,parser_canonical_sha256=hashlib.sha256((repo/'tools/census/r55_n1_pass_slots.py').read_bytes().replace(b'\r\n',b'\n')).hexdigest(),
        scope='three static candidate passes only; not runtime selection or full catalogue coverage',passes=[])
    result['selected_sgd'] = selected_sgd
    for ename,pid in SELECTED:
        _,fam,off,count,sides=next(e for e in effects if e[0]==ename)
        row=data[off+24*pid:off+24*pid+24]
        assert row[5]==0 and row[0]!=0 and not any(row[2:5])
        selected_stages=[stage_records[f][fam[f][ordinal-1]] for f,ordinal in enumerate(row[:6]) if ordinal]
        tables=[]
        for user_table,sid in enumerate(row[18:22]):
            if sid==255:continue
            block,entries=parser.cook(data,sides[sid])
            lo,hi=sides[sid]
            tables.append(dict(user_table=user_table,side_index=sid,member_start=lo,bytes=hi-lo,
                sha256=hashlib.sha256(data[lo:hi]).hexdigest(),block_qwords=block,
                entries=[dict(table=t,semantic=f'{h:08X}',family=SEMANTICS[h],kind=k,flags=fl,qword=q,
                    byte_offset=8*q,access='descriptor-declared; actual selected ISA liveness/footprint UNKNOWN')
                    for t,h,k,fl,q in entries if h in SEMANTICS]))
        result['selected_sgd']['passes'].append(dict(effect=ename,pass_index=pid,
            pass_row_sha256=hashlib.sha256(row).hexdigest(),pass_row=row.hex(),stages=selected_stages,tables=tables))
    result['limits']=[
        'No selected ISA descriptor-load-to-data-load proof or native reflection proof is claimed.',
        'No runtime scene/material selection, race or universal stock exclusion observed.',
        'Three candidate passes do not certify every catalogue material;750/908 sink source identity is constructor-proved, not native completion wiring.',
        'CPU retire queue words are not native resource/content generations or GPU completion.',
        'Full source borrow issuer, native API wiring and CPU source scheduling remain parent-owned prerequisites.',
        'No body replay, dummy renderer context, TLS mirror or guessed native generation authorized.',
    ]
    result['counts']={key:len(result[key]) for key in ['functions','spans','relocations','source_files','missing_sources']}
    result['counts'].update(contracts=len(CONTRACTS),packet_groups=len(cfg),selected_passes=len(SELECTED))
    outputs={'contracts.tsv':table(FIELDS,CONTRACTS),
        'names.tsv':table(['va','name','kind','comment'],[(a,n,'function','Proposed role alias; preserve existing name. Static typed-retire-access; not canonical-applied.') for a,n in NAMES.items()]),
        'evidence.json':json.dumps(result,indent=2)+'\n'}
    for name,text in outputs.items():
        path=out/name
        if args.write:path.write_text(text,encoding='utf-8',newline='\n')
        else:assert path.read_text(encoding='utf-8')==text, f'stale evidence: {path}'
    print(json.dumps(dict(mode='write' if args.write else 'verify',counts=result['counts'],
        production_gate=result['production_gate'],selected_shader_access_closed=False),indent=2))


if __name__=='__main__':
    main()
