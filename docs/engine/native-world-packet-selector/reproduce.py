#!/usr/bin/env python3
"""Original-ELF static evidence collector; no title execution or runtime tests.

Default verifies retained bytes/TSVs. --write regenerates only this directory's
three machine outputs. Text fingerprints use LF canonical bytes, ELF is raw.
"""
import argparse
import hashlib
import importlib.util
import json
from pathlib import Path
import struct
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
BASELINE = '27f4553c48efb88a016e628b2f5c6a00c44f68a7'
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
HELPER = 'tools/census/r53_z1_elf.py'
HELPER_SHA = '9117bbf97452300f192690411214907cbf8647496058d05299f63d657cdb5f90'
FUNCTIONS = {
    0x01180F50: 'ConstructWorldProxyVariants',
    0x01493920: 'InitializeCompositeWorldProxyBase',
    0x01493B30: 'InitializeWorldDrawRowHeader',
    0x05C3ED70: 'RefreshSelectedCompositeDefinition',
    0x05C6A210: 'BuildSourceCpuRowsAndStartupSlot',
    0x05C71CA0: 'MutateCompositeSourceRecord',
    0x06374D10: 'PublishPedWorldSourceRecord',
    0x06375440: 'InvokePedWorldDrawRowBuild',
    0x06375450: 'BuildPedWorldDrawRowCategories',
    0x0637B150: 'RefreshCompositeSourceAndDrawRowCategories',
    0x0047CBA0: 'CopyWorldSourceCallable32',
    0x000012D0: 'NullVirtual_ret',
    0x02A61D80: 'ResetAndInitializeWorldDrawRows128',
    0x0636D2A0: 'UpdateWorldDrawRowMaterialMetadata',
    0x063763D0: 'UpdateWorldDrawRowResourceMetadata',
    0x06377AC0: 'UpdateWorldDrawRowNumericMetadata',
    0x06371200: 'RefreshPedWorldFramePackets',
    0x014BF6F0: 'RefreshCompositeSelectedAlias',
    0x014BEC20: 'CopyWorldDrawRowsAndMetadata',
    0x014C1510: 'PrepareWorldSourceRowsForDraw',
    0x014A8070: 'CopyFourReserveFramePackets',
    0x00147360: 'BindWorldDrawRows',
    0x0653C670: 'BindReservePacketOrIndependentDefault',
    0x00933580: 'BindRetailCpuStructuredBuffer',
    0x00936560: 'EncodeCpuStructuredBufferPointer',
    0x011AC310: 'DestroyWorldProxyRows',
}
# Every span start/end is checked against a complete FDE-entry linear decode.
SPANS = [
 (0x011812BF,0x011812F2,'ped-constructor-vptr'),
 (0x01181AD5,0x01181B13,'composite-constructor-vptr'),
 (0x05C6C2AC,0x05C6C44F,'packed-source-category-all-arms'),
 (0x05C6C4D7,0x05C6C53E,'later-source-flag-preservation'),
 (0x05C6D5BD,0x05C6D5E0,'late-source-flag-preservation'),
 (0x06375B70,0x06375B9E,'ped-row-reset'),
 (0x063762D9,0x06376393,'ped-category-store-all-arms'),
 (0x0637B45F,0x0637B49F,'composite-row-reset'),
 (0x0637B8CE,0x0637B989,'composite-category-store-all-arms'),
 (0x02A61D8B,0x02A61EA9,'row-initialization-and-publication'),
 (0x06375302,0x0637540A,'inline-embedded-queued-builder'),
 (0x063720A3,0x06372138,'ped-packet-summary-frame-copy-order'),
 (0x063736DE,0x06373F0C,'ped-no-packet-zero-summary-rejoin'),
 (0x0637277B,0x06372856,'ped-source-row-reads-after-frame-copy'),
 (0x014BFC40,0x014BFD11,'composite-frame-copy-summary-order'),
 (0x014C0013,0x014C083D,'composite-no-packet-zero-summary-rejoin'),
 (0x014BEC34,0x014BEC6B,'row-memcpy-before-count'),
 (0x014BF2D6,0x014BF32A,'frame-row-grow-failure'),
 (0x001479B0,0x00147A59,'ordinary-unchecked-selector-and-pointer-encoding'),
 (0x0653C670,0x0653C741,'packet-binder-header-only'),
 (0x00936585,0x00936622,'nonzero-stride-pointer-no-copy-arm'),
 (0x011AC37A,0x011AC3E9,'destroy-frame-then-source-rows'),
]
CELLS = {
 0x0A34D200:0x06371200, 0x0A34D220:0x003E85D0,
 0x0A34D3A0:0x06374D10, 0x0A34D3E0:0x014BF6F0,
 0x0A34D400:0x018E9340,
}
HEADER = ['owner','site','receiver','operation','publication','last_cpu_use','writer_exclusion','native_interface','evidence','proof_limit']
ROWS = [
 ['source-classifier','05C6C42E','S row16 at [S+10]+16*i; hash h from builder scratch [stackbase+620+4*i]','h=9681DED9:0;84533F51:1;7B953E23:2;C1103DBF:3;zero/other:4; replace bits19..21','row count increment05C6C2E5 precedes intermediate/full stores','row category consumed0637631E /0637B913','enter before05C71CA0 first source mutation and model lookup','publish_source_category(writer,ActualS,actual_definition,row_i,h,packed_word)','05C6C2AC..05C6C44F','completed builder product only; not intermediate count visibility'],
 ['row-reset','02A61E71','outer+2F0 header; n=S+1C','count0; grow/free old if needed; initialize category0 on all n rows; publish count n','02A61EA9 after initialization','subsequent category override or frame memcpy','before header count0 and allocation/free','begin_owned_rows(writer,actual_outer,actual_source,n)','02A61D80 FDE','allocation-null skips null first row then proceeds; preserve source failure, no fabricated success'],
 ['ped-category','06376341','outer=payload[0]; S=[outer+150]; source row=[S+10]+16*i','c=(word>>19)&7; if c==4 remap[(word>>12)&7]; invalidated-current-index arm remap[5]','store row+60 after resource/numeric helpers','063720F8 then014BEC62','builder invocation must inherit source transaction; not bank lock alone','publish_owned_row(writer,outer,S,i,category,initialized_row)','063762D9..06376393;09E1F2D0','normal producer codes0..4 ->0..3; foreign codes5..7 not clamped'],
 ['composite-category','0637B939','outer in RDI; S=[outer+150]; source row=[S+10]+16*i','same extraction/remap and remap[5] branch','store row+60 after resource/numeric helpers','014BEC62 then014BFCE5 summary on source rows','before0637B150 source replacement and dependency changes','publish_owned_row(writer,outer,S,i,category,initialized_row)','0637B8CE..0637B989;09E1F2D0','same category proof; not proof all arbitrary same-address objects are this producer'],
 ['builder-child','06375302','32byte {outer,entity,definition,byte flag,padding}; embedded outer+9D0 or queued copy','bit8 embedded invoke06375440/copy0047CBA0/drop000012D0; else bit9 queue0071BC30; else inline06375450','publication of callable is not completed row publication','actual06375450 tail including00C7BC80, or actual scheduler invoke/drop retirement','attach inherited non-thread-affine child ticket before raw payload publication','child_attach_invoke_drop_ack(actual_payload,actual_queue_or_embedded_identity)','06375302..0637540A;06375440;0047CBA0','copy/drop retains nothing; parent scheduling/seal must await actual invoked result, not parent return'],
 ['frame-copy','014BEC62','dst=outer+5B0;src=outer+2F0; ptr at+10/count+C','copy128*n row bytes; metadata copy; no retain of embedded resource pointers','dst count at014BEC67 after memcpy','category001479B7; later other row consumers need their own capture','same source protection through memcpy, destination publication and owned-byte capture','capture_owned_rows_and_native_resources(writer,ActualOuter,ActualRowPublication)','014BEC34..6B;014BF2D6..32A','source==dest skips row copy; grow frees old before allocation; null allocation INT41'],
 ['ped-packet-order','063720CB','ext;outer+880 four headers;[outer+300] rows','copy four packets; queue reserve IDs at063720DA; summary source row+63; framecopy06372133','copy completed before reserve return append','source rows ALSO read after framecopy at063727A4/+74,063727AF/+78,063727F0/+61','before ext IDs/counts/packet allocation and source row reads; preserve admission through whole update','capture_packet_bytes_and_rows_then_cpu_return(writer,actual_ext,actual_arena)','063720A3..06372138;0637277B..06372856','frame memcpy ends only that copy borrow, NOT all original CPU source uses'],
 ['empty-packets','06372115;014BFD02','missing ext; four headers already zeroed; count outer+5A8','skip packet copy/return; write source row+63=0 for n rows; ped rejoin framecopy; composite rejoin return','06373F07->06372125;014C0838->014BFD11','ped still performs later source-row reads','same writer/capture interval as nonempty update','publish_empty_packet_selection(writer,ActualOuter,ActualRows)','063736DE..06373F0C;014C0013..014C083D','per-group count0 also leaves that headerzero; not a successful nonempty copy'],
 ['composite-order','014BFC4E','same offsets; distinct update owner','frame row copy first; packet copy014BFCA2; source+63 summary later','category copied; newly written source summary is not recopied in this call','014BFCE5 source category read','source and dest publication share capture admission','capture_source_ordered_frame_product(writer,actual_outer)','014BFC40..014BFD11','do not silently reorder source summary into destination'],
 ['ordinary-selector','001479B7','[outer+5C0]+rowoffset category; packet=outer+880+16*c','unchecked category; pointer!=0 and count!=0 explicit else independent defaultC02F010','pointer descriptor writes00147A36/40/51; no payload memcpy','category001479B7; pointer001479BF; count001479D8 or diagnostic reload001479F2','native capture ends raw borrow only after real owned-byte copy; binder uses owned product','select_owned_packet(ActualRows,c,ActualPackets,ActualDefault,actual_semantic)','001479B0..00147A59','do not clamp unknown raw category; typed producer receipt licenses four packet indexing'],
 ['packet-binder','0653C670','RDI points to actual packet header; ptr+0/count+8','nonzero ptr/count ->00933580 with bytecount4*count,stride4; otherwise independent default','00936560 nonzero-stride arm encodes address; NO CPU payload copy','pointer0653C677; count0653C67F or guarded reload0653C70E','retain actual header publication through last scalar read; native copy separately','bind_owned_packet_or_default(binding,range_upload_receipt)','0653C670..740;00936585..00936622','prior report transient-copy wording corrected; original GPU reads borrowed packet bytes'],
 ['row-destroy','011AC37A','same constructor-backed outer; owned destination/source arrays','count0 then free dest5C0; count0 then free source300; null headers','011AC39E destfree before011AC3D2 sourcefree','last raw borrow must precede these frees','outer teardown admission inherited before source drops/locks','unpublish_rows(writer,ActualOuterPublication); retain native recorded leases','011AC37A..011AC3E9','not a wait for CPU borrowers or native GPU completion'],
]

def sha(b):
    return hashlib.sha256(b).hexdigest()

def canon(p):
    return p.read_bytes().replace(b'\r\n', b'\n')

def classify(h):
    return {0x9681DED9:0,0x84533F51:1,0x7B953E23:2,0xC1103DBF:3,0:4}.get(h,4)

def collect(elf_path):
    helper = ROOT / HELPER
    assert sha(canon(helper)) == HELPER_SHA
    spec = importlib.util.spec_from_file_location('selector_elf', helper)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    e = mod.Elf(elf_path)
    assert sha(e.data) == ELF_SHA
    functions = []
    decoded = {}
    for va,name in sorted(FUNCTIONS.items()):
        start,end = e.func(va)
        assert start == va, hex(va)
        ins = e.insns(start,end)
        assert ins and sum(i.size for i in ins) == end-start, hex(va)
        decoded[va] = ins
        functions.append(dict(va=f'{start:08X}',end=f'{end:08X}',name=name,
                              length=end-start,sha256=sha(e.read(start,end-start)),
                              bytes=e.read(start,end-start).hex(),
                              instructions=[dict(va=f'{i.address:08X}',bytes=i.bytes.hex(),
                                                 mnemonic=i.mnemonic,operands=i.op_str) for i in ins]))
    spans=[]
    for a,b,name in SPANS:
        f=e.func(a)
        ins=decoded[f[0]]
        boundaries={i.address for i in ins}|{f[1]}
        assert a in boundaries and b in boundaries,(name,hex(a),hex(b))
        spans.append(dict(name=name,va=f'{a:08X}',end=f'{b:08X}',fde=f'{f[0]:08X}',
                          bytes=e.read(a,b-a).hex(),sha256=sha(e.read(a,b-a))))
    phoff=struct.unpack_from('<Q',e.data,32)[0]
    pes,pn=struct.unpack_from('<HH',e.data,54)
    dyn=next(struct.unpack_from('<IIQQQQQQ',e.data,phoff+i*pes) for i in range(pn)
             if struct.unpack_from('<I',e.data,phoff+i*pes)[0]==2)
    tags={}
    for o in range(dyn[2],dyn[2]+dyn[5],16):
        tag,val=struct.unpack_from('<qQ',e.data,o)
        if tag==0:break
        tags.setdefault(tag,val)
    rel={}
    for o in range(e.off(tags[7]),e.off(tags[7])+tags[8],24):
        cell,typ,add=struct.unpack_from('<QQq',e.data,o)
        if typ&0xffffffff==8:rel[cell]=add
    for cell,target in CELLS.items():assert rel[cell]==target
    remap=list(e.read(0x09E1F2D0,8))
    assert remap==[1,2,3,0,0,0,0,0]
    domain=sorted({remap[k] if c==4 else c for c in range(5) for k in range(8)})
    assert domain==[0,1,2,3]
    # Intraprocedural control-flow closure for the paired 272/16-byte
    # appends. Calls are treated as returning; this does not prove callee
    # termination, races, or the absence of an infinite loop.
    table_va=0x09D2C644
    table_bytes=e.read(table_va,40)
    table_targets=[table_va+struct.unpack_from('<i',table_bytes,4*k)[0] for k in range(10)]
    imap={i.address:i for i in decoded[0x05C6A210]}
    visited=set()
    pending=[0x05C6B1FB]
    terminals=set()
    while pending:
        pc=pending.pop()
        if pc in visited:continue
        visited.add(pc)
        if pc==0x05C6C2E5:
            terminals.add(('paired_append',pc))
            continue
        assert pc in imap,hex(pc)
        i=imap[pc]
        if i.mnemonic in ('ret','int','ud2'):
            terminals.add((i.mnemonic,pc))
            continue
        nxt=pc+i.size
        if i.mnemonic=='jmp':
            if pc==0x05C6B439:pending.extend(table_targets)
            else:
                assert i.operands[0].type==mod.cs.x86.X86_OP_IMM,hex(pc)
                pending.append(i.operands[0].imm)
        elif i.mnemonic.startswith('j'):
            pending.extend([nxt,i.operands[0].imm])
        else:pending.append(nxt)
    assert terminals=={('paired_append',0x05C6C2E5),('int',0x05C6CB6B)}
    # Exact opcode assertions supplement full-ELF and full-FDE identity.
    needles={0x05C6C42E:'89480a',0x06376341:'41885cd360',
             0x0637B939:'458874d360',0x02A61E71:'40887060',
             0x001479B7:'0fb6440860',0x009365D6:'458937'}
    for va,h in needles.items():assert e.read(va,len(bytes.fromhex(h))).hex()==h
    exports=[]
    for va in sorted(FUNCTIONS):
        p=Path('D:/SkylineVice/target/pseudoc')/f'{va:08X}'[:2]/f'{va:08X}.c'
        exports.append(dict(va=f'{va:08X}',available=p.exists(),
                            raw_sha256=sha(p.read_bytes()) if p.exists() else None))
    return dict(schema='native-world-packet-selector-v1',baseline=BASELINE,
                original_elf_sha256=ELF_SHA,helper=dict(path=HELPER,canonical_sha256=HELPER_SHA),
                extractor_canonical_sha256=sha(canon(Path(__file__))),
                original_functions=functions,aligned_spans=spans,
                relocation_cells=[dict(cell=f'{k:08X}',target=f'{v:08X}') for k,v in sorted(CELLS.items())],
                category_remap=dict(va='09E1F2D0',bytes=remap,sha256=sha(bytes(remap))),
                paired_source_appends=dict(start='05C6B1FB',paired_append='05C6C2E5',
                    original_failure='05C6CB6B',visited_instruction_count=len(visited),
                    jump_table=dict(va=f'{table_va:08X}',bytes=table_bytes.hex(),
                        targets=[f'{v:08X}' for v in table_targets]),
                    limit='intraprocedural CFG; calls returning; no termination/concurrency proof'),
                classifier_cases={f'{h:08X}':classify(h) for h in [0x9681DED9,0x84533F51,0x7B953E23,0,0xC1103DBF,0x12345678]},
                admitted_completed_source_codes=list(range(5)),admitted_completed_row_categories=domain,
                foreign_unchecked_codes=[5,6,7],source_exports=exports,
                gates=dict(category_producer_domain_closed=True,source_order_contract_closed=True,
                           native_capture_implemented=False,parent_scheduling_seal_proved=False,
                           selected_shader_access_proved=False,production_gate=False,
                           original_packet_binder_copies_payload=False),
                scope='Static original code; no observed execution/race/universal exclusion; no runtime/build/test/boot/GPU/window/IDA write')

def main():
    ap=argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--elf',type=Path,default=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf'))
    ap.add_argument('--write',action='store_true')
    args=ap.parse_args()
    obj=collect(args.elf)
    contracts='\t'.join(HEADER)+'\n'+'\n'.join('\t'.join(r) for r in ROWS)+'\n'
    assert all(len(r)==len(HEADER) for r in ROWS)
    names='va\tname\tkind\tcomment\n'+'\n'.join(f'{va:08X}\t{name}\tfunction\tQueued role/alias only; source-only packet selector evidence; preserve existing meaningful names.' for va,name in sorted(FUNCTIONS.items()))+'\n'
    outputs={'evidence.json':json.dumps(obj,indent=2,ensure_ascii=False)+'\n',
             'contracts.tsv':contracts,'names.tsv':names}
    for filename,text in outputs.items():
        p=HERE/filename
        if args.write:p.write_text(text,encoding='utf-8',newline='\n')
        else:
            actual=p.read_text(encoding='utf-8')
            if filename=='evidence.json':
                # Live pseudo-C is supplementary and may be re-exported/named by
                # the canonical single writer; pin its captured version, not its
                # later contents. Original ELF/functions/spans must remain exact.
                prior=json.loads(actual)
                obj['source_exports']=prior['source_exports']
                assert prior==obj,filename
            else:assert actual==text,filename
    print(json.dumps(dict(mode='write' if args.write else 'verify',
                          original_elf_sha256=obj['original_elf_sha256'],
                          functions=len(FUNCTIONS),aligned_spans=len(SPANS),
                          relocation_cells=len(CELLS),contracts=len(ROWS),
                          row_category_domain=obj['admitted_completed_row_categories'],
                          gates=obj['gates']),sort_keys=True))

if __name__=='__main__':
    main()
