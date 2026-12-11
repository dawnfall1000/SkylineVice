"""Read-only source/ELF evidence collector; not a runtime test or installer.

Run from this worktree using py -3.12. All generated files stay beside this file.
Instruction starts/ends are decoded from verified original FDEs. Entry windows
are requests for version-aware integration, never permission to replay mixed code.
"""
from pathlib import Path
import argparse
import bisect
import csv
import hashlib
import importlib.util
import json
import struct
from typing import Any

SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
RUNTIME = '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
RESEARCH = '1da32d59cb0568dfc97aeed306f6173daad4a7b8'
FIELDS = 'owner site receiver operation publication last_cpu_use writer_exclusion native_interface evidence proof_limit'.split()
# These are distinct source operations, not a census of all executable writers.
CONTRACTS = [
('world-fill','064C2BF0','EDI source index','read phase; select fill','before 064C2C38','both traversals and nested replay','same domain before source lookup','begin_publication','064C2BF0 064C2D20','no existing universal exclusion'),
('world-fill-type35','064C2D20','RDI update slot; RSI selection mask','fill raw entity/proxy rows','before 064C2D5D source load','both stage-local captures','inherit fill domain','publish_rows','064C2D20','entry assumes protected slot/inputs'),
('world-sort','06210F50','RDI pointer to u32 work index; slot resolved at06210F86','sort 32-byte rows in 40-byte headers','004B6BA0 in-place sort','final stage capture','same publication builder scope','finish_list_build','06210F50 004B6BA0','fill return is not sealed publication'),
('world-queue','01917610','RDI phase','append exact 67/69/70/71 records','accepted ring store, not callback initialization','last CPU use or discard plus children','transfer source token; no new read lock','attach_record','01917610 08BD23B0','no production token issuer proved'),
('picker-ingress','01EB3210','request inputs; see original entry','reserve then fill 112/96/8-byte input rows','before source read and reservation','snapshot plus selected replay','seal whole ingress transaction against snapshot/reset','publish_picker_request','01EB3210','CAS count is reservation, not completed row'),
('picker-snapshot','0036E3F0','RDI phase','copy requests/bounds; reset input counts','before first snapshot read','picker last replay/post-call read','completed-ingress seal; same domain','seal_picker_capture','0036E3F0 0645C4D0','shallow copy is not referent ownership'),
('picker-queue','019168A0','RDI phase','append callback01317B80 type45','accepted store01916987','last picker replay/abort read','transfer exact bank/phase publication','attach_record','019168A0 01317B80','kind2 join does not seal A graph issuers'),
('composite-replay','003E85D0','RDI self; RSI params','store raw self; synchronous recursive drain','003EC5EC or003EC932','post-call next read and end drain','inherit source borrow; native replay only','capture_owned_composite','003E85D0 003E81B0','mixed renderer body never stock fallback'),
('child-collect','0638A060','outer; actual child graph','collect raw outer/child bucket nodes','before child graph walk','003E7D54 next read and map clear','protect outer+844/+848 and row storage','capture_owned_child','0638A060 07D0A350 07D09BA0','inlined node publishers bypass07D0A350'),
('child-replay','003E77F0','RDI map','sorted bucket callback then outer+188','inherit map creation domain','post-call next read;003E801D/8024 clear','same borrow; no stock renderer replay','replay_owned_nodes','003E77F0 06391B10 06390950','null and nonnull child owners differ'),
('bucket9-bind','010D8130','no args callback; EDI=1 into010D8140','bind semanticC62BA40/backingC62BA48','039509A0 source publication','native recording retains resource lease','same capture/rebind domain','capture_bucket9_binding','010D8130 010D8140 039509A0','native bind primitive exists; callback unwired'),
('entity-rebuild','06047E50','RDI entity; RSI linked; RDX optional source','entity flag/link/proxy replacement','before06047E82','outer fields and nested work complete','enter before earliest entity write','with_writer_scope','06047E50 06047BC0','body mixed; no whole-body gateway certified'),
('alternate-wrapper','0638C450','RDI outer; original args retained','mutate+B50/+B06 then common rebuild','wrapper entry, not0638C781','wrapper continuation completes','outer writer scope','with_writer_scope','0638C450 0310D940','common rebuild hook too late'),
('alternate-rebuild','0310D940','outer and saved inputs','write+B06/+B08/+830; call0638CCD0','before0310D9AA','wrapper continuation and child work','inherit outer scope or enter before own writes','with_writer_scope','0310D940','0310DEE9 is callsite not entry'),
('child-rebuild','0638CCD0','RDI outer; RSI entity; RDX source; AL status','replace child arrays; mutate/unlink','before0638CCF2','child returns;0xC0 record recycle','nested inherit; preserve AL incl false after writes','with_writer_scope','0638CCD0 00684800','child callbacks/derived cleanup not CPU leaf proof'),
('composite-release','011BC160','RDI self; remaining args original','exchange+E4; dependency/type14 drop; enqueue/delete','before011BC169','entire release and immediate/pool return','outer scope before queue lock','with_release_scope','011BC160 011BC2B0','queue helper alone too late'),
('alternate-release','011BC7B0','RDI self; flag self+129 bit7','exchange+E4; enqueue or inline delete','before011BC7C1','entire release including inline free','scope beforeE639F70','with_release_scope','011BC7B0','29 RELA slots not only two alternate classes'),
('release-bypass-A','033CAC80','RDI self','write+180 then tail011BC2B0','before033CAC87','tail and deleting target00C95BA0','outer release scope','with_release_scope','033CAC80','011BC2B0 entry misses first mutation'),
('release-bypass-B','03962800','RDI self','write+41D8 then tail011BC2B0','before03962807','tail and deleting target0351B300','outer release scope','with_release_scope','03962800','011BC2B0 entry misses first mutation'),
('composite-destroy','011ABD60','RDI self','vptr rewrite;+150 exchange/drop; child retirement','before011ABD8B','deleting wrapper final slot return','inherit writer; retirement resource split needed','destroy_source_graph','011ABD60 011ABCB0','body-only+70 and free+78 distinct'),
('alternate-destroy','01C794C0','RDI self;06389180 exact tail alias','vptr rewrite; child record teardown','before01C794D8','free/pool-return wrapper completion','inherit writer including wrappers','destroy_source_graph','01C794C0 01C793E0 01C79410 06390BB0','descriptor release below0039E860 mixed'),
('child-record-destroy','003A9F90','RDI 0xC0 record','child+8 then unlink/compact/free+B0','before003A9FBA callback','paired003AA0D0 record return','inherit rebuild/outer destroy; direct coverage too','destroy_child_record','003A9F90 003AA0D0','direct child rejection+8 bypasses helper'),
('queue-drain','06274260','scheduler callback','locked deleting+78','beforeE639F70 acquisition','last callback and bank reset','world admission BEFORE bank lock','with_drain_scope','06274260 011BC680 0390ACE0','must not block on own un-kicked batch'),
('skin-source','06374D10','RDI outer; original entity/definition args','in-place or replace outer+150','before source writes/mutator','child actual invoke/drop retirement','shared writer domain with child handoff','source_write_transaction','06374D10 0637B150 05C71CA0','new record refcount1 does not own entity/definition'),
('skin-selected-alias','06371200','RDI outer','mutate selected record; publish+158 alias','before0637122F','all source reads and alias consumers','same source domain; no added retain fiction','publish_selected_source','06371200 014BF6F0 014C08B0','selected alias not independent ref'),
('skin-child','05C707A0','RDI payload three qwords S/entity/definition','write S effect/resource/child arrays','parent starts before05C71CCC','invoke OR cancellation/drop plus actual child retirement','inherit exact source transaction across embedded/queued arms','transfer_writer_child','05C707A0 05C707C0 05C44070 05C444B0','submit or05C72506 join is not retirement'),
('postdrain','03F66D10','no extra semantic argument proved','PtFx gate; exchanges; two retire-bank calls; counters','after queue drain; not world seal','all invoked callbacks return','no blanket world lock across PtFx wait','postdrain_cpu_and_retire','03F66D10 03F66DD0 02F38C10 02F39910','not RET; no universal A/B exclusion'),
('postdrain-retire','002A5430','no args','rotate banks; live-bit clear/pool returns; callbacks','before each reclaimed admitted reference','last source CPU use, not GPU fence','same domain for aliased source retire; alias audit pending','retire_source_records','002A5430 00351970 00A6B540 0626DBD0','scheduled0626DBD4 also calls;4 nonnull callbacks; not proved all world-disjoint'),
('world-alternate-queue','06454820','RDI phase; table09ED2950','additional B3F4EB0==0 producer before01917610','before update-bank source reads','actual callback CPU completion/discard','same domain or prove branch excluded after064D3CCE','attach_alternate_record','019174A0 06454820','019174A0 always adds66;zero gate additionally queues table arms then rejoins01917610'),
('source-handle-rebind','032E6050','RDI proxy; new handle original input','retain new;exchange+E4;release old','before new retain and032E6090 exchange','old reset/ring return and publication complete','shared source writer scope including six callers','rebind_dependency_handle','032E6050 011BD2B0','five callers outside06047E50; class alias closure still required'),
('type30-registry','00CCDFC0','registry record and reflected definition original inputs','publish pointer before nested factory/assign','before00CCE9C9 then through00CCB2C0','complete heterogeneous type/key capture','same world domain; nested inherit','with_registry_publication','00CCDFC0 00CCFAC0 00CD1A60 00CD16D0 00CD4D90 06738BD0','resource-contract/ecda5f54 closes static types; runtime borrow still absent'),
('type30-buffer-map','03828380','original logical buffer templates/key','default/semantic and keyed publication','before map/default writes','owned structured generation/range acquired','same domain through064D9FF0 insert/rehash and0699D430 teardown','capture_owned_structured_root','03828380 064D9FF0 0699D430','existing owner coherent-acquire extension needed; no separate catalogue'),
('type30-image-map','04090E10','materialized curve definition','default/keyed root publication after occupied-control store','whole caller and064D9830;semantic064D9620','owned image/view/content acquired','same domain;064E8860 before root decrement','capture_owned_image_root','04090E10 064D9830 064D9620 064E8860','separate from siblingCC65B30;actual upload receipt required'),
('type30-bootstrap','06486730','bootstrap stage original input','zero both map headers/defaults/semantics','before any admitted read or as same-domain writer','bootstrap publication complete','same domain or proved initialization-before-read','initialize_resource_maps','06486730','not zeroing allocated groups;see sibling source receipt'),
]
# Entry scope candidates. A window is not a license to run the original body.
ENTRIES = {
'064C2BF0':'BeginWorldListPublication','064C2D20':'FillType35WorldLists',
'06210F50':'SortPublishedWorldLists','019174A0':'QueueWorldPhase',
'01917610':'AppendWorldPhaseRecords','01EB3210':'PublishPickerRequest',
'0036E3F0':'SnapshotPickerRequests','019168A0':'AppendPickerRecord',
'003E77F0':'ReplayRawOuterChildBuckets','06047E50':'RebuildEntityProxySource',
'0638C450':'MutateAlternateProxyWrapper','0310D940':'RebuildAlternateProxyCommon',
'0638CCD0':'RebuildAlternateProxyChildren','00684800':'MutateAlternateChildGroups',
'011BC160':'ReleaseCompositeProxySource','011BC7B0':'ReleaseAlternateProxySource',
'011BC2B0':'EnqueueOrDeleteProxySource','033CAC80':'ReleaseProxySourceBypass180',
'03962800':'ReleaseProxySourceBypass41D8','011ABD60':'DestroyCompositeProxyBody',
'011ABCB0':'DeleteCompositeProxyAndReturnSlot','01C794C0':'DestroyAlternateProxyBody',
'01C793E0':'DeleteAlternateProxyB60','01C79410':'DeleteAlternateProxyPooled',
'06390BB0':'DeleteAlternateProxyB40','003A9F90':'DestroyAlternateChildRecord',
'06274260':'DrainScheduledProxyDeletionBank','011BC680':'DrainProxyDeletionBank',
'0390ACE0':'DrainAndFlipProxyDeletionBanks','08B25B30':'ShutdownProxyDeletionBanks',
'06374D10':'PublishCompositeSourceRecord','0637B150':'RefreshCompositeSourceRecord',
'05C71CA0':'MutateCompositeSourceRecord','05C707A0':'InvokeCompositeSourceWriterTriple',
'05C707C0':'BuildCompositeSourceRecordArrays','05C44070':'InvokeEmbeddedSourceWriterA',
'05C444B0':'InvokeEmbeddedSourceWriterB','06371200':'PublishCompositeSelectedAlias',
'014BF6F0':'RefreshCompositeSelectedAlias','014C08B0':'MutateSelectedCompositeSource',
'0637B0F0':'DropCompositeSourceReference','011BBFD0':'ClearCompositeSourceReference',
'00333060':'AppendOuterKeyMaskChildRow','03F66D10':'PostRenderDrainCpuAndRetire',
'03F66DD0':'ConditionalPostDrainPtfxWork','002A5430':'RotateAndRetireSourceRecordBanks',
'039509A0':'PublishSelector9StructuredBinding',
'06454820':'AppendAlternateWorldPhaseRecords','032E6050':'RebindProxyDependencyHandle',
}
PRESERVE_NAMES = {
'019174A0':'RunRetailBillboardFrameJobCandidate',
'01917610':'BillboardDepthRenderPhase_Slot25',
'01EB3210':'ColorPicker_QueueRequest',
'0036E3F0':'ColorPicker_SnapshotRequestQueues',
'019168A0':'ColorPickerRenderPhase_BuildDrawList',
'06371200':'PedSkinReserve',
}
SITES = '''064C2C38 064C2D5D 064C2F08 064C3C8B 064C3E50 064C3BEC
064C3DD3 064C3F54 064C4003 064C506D 01917705 01917733 01917C11 01917C3F
01917D13 01917D41 01917F17 01917F45 01916959 01916987 08BD23B0 08BBEF4B
01EB33F9 01EB352B 01EB35EE 01EB370C 0036E422 0036E4AA 0036E4BA 0036E4CA
0645C6DC 064FE615 064FE7CD 064FE7E5 08BD3B05 08BD3B19 08BD278D 08BD175B
003EC5EC 003EC932 003EC681 003EC9C8 003E7C51 003E7C5D 003E7D05 003E7D4E
003E7D54 003E801D 003E8024 07D0A4F5 07D0A52A 07D09CD3 0638AA4B 0638ADCB
0638AE55 02DC8FB2 02DC95C7 07D0A1AC 010D8177 010D81D8 03950A7D 03950AD4
06047E82 06049ECF 0310D9AA 0310D9CD 0310DEE9 0638CCF2 0638CD05 0638CD15
0638CEBB 003A9FBA 003AA031 003AA085 011BC169 011BC7C1 011BC3F8 011BC9C3
033CAC87 03962807 011ABD8B 011ABD8E 011ABD9E 01C794D8 011BC6C8 062742A8
08B25CA8 08B25D17 064E5009 064E5068 06374FF8 06375020 0637B390 05C71CCC
05C724ED 05C72501 05C72506 063718D7 014BF9FA 014BFF99 05C44152 05C44313
05C44408 05C445AE 05C44685 05C44759 05C44810 08BD49AA 03F66DC3 03F66DC8
0652B736 0652B73D 0652B752 0652B759 063720DA 003331AF 031117DF 0638DB41
0638E268 06391D03 06391D20 01917559 01917589 0191759A 019175A7 019175F2
06454917 06454A5F 06454BEF 064D3CCE 08BD1BC0 08BBD149 08BD1CEB 08BD2510
011FA271 011FA433 011FA576 0626DBD4 042DA553 032E6090 01EB3355 00CCE9C9
064D978B 064D9AD9 064D9ADD 064D9B57 064D9B5C 04090F87 064E8880 064E8B76'''.split()
SOURCES = '''064C2BF0 064C2D20 06210F50 004B6BA0 019174A0 01917610 019168A0
01EB3210 0036E3F0 0645C4D0 01317B80 013191B0 011F9F10 011FD3C0 01200FF0
011FC350 064FE420 08BD3A50 08BD10E0 08BD4040 003E85D0 003E81B0 003E77F0
0638A060 07D0A350 07D09BA0 07D09830 00CFABB0 00CFAB30 00CFAB70 02DC91C0
02DC8D40 02DC9370 07D0A710 07D09F40 010D8130 010D8140 039509A0 0648A260
06391B10 06390950 063E0F90 063E13A0 063E14E0 063E15F0 063E1870
06047E50 06047BC0 03CEDA20 0638C450 0310D940 0310D760 0638CCD0 00684800
003A9F90 003AA0D0 011BC160 011BC7B0 011BC2B0 033CAC80 03962800 011ABD60
011ABCB0 01C794C0 01C793E0 01C79410 06390BB0 011BC680 06274260 0390ACE0
08B25B30 011BCBE0 0039E860 003AA240 07D118E0 011BD2B0 01913AB0 00BDCFC0
011BBFD0 0637B0F0 06374D10 0637B150 05C71CA0 05C707A0 05C707C0 05C71940
05C44070 05C444B0 01E77230 0071BC30 08ABE6B0 06371200 014BF6F0 014C08B0
00351970 03F66D10 03F66DD0 03F66E00 02F38C10 02F39910 08D2C1B0 08D2BFC0
002A5430 002A5920 002A5880 002A5360 00A6B540 0652B4D0 0653C490
037C9230 037C9480 037C9790 038D7790 063701A0 0636D7E0 061C14E0 061C2510
06210FA0 061D6E30 061DBF50 061EBB50 06265E50 01EA8870 06267E80 01EB38F0
01848C70 061A5030 06225570 069A7B20 069A8460 069A84E0 06454820 064D2A90
032E6050 006A75B0 05075550 058EA8A0 058EF040 05965720 00D58750 011BB690
01CAC1F0 0423A150 08B9CE30 0626DBD0 0134EF90 06454E00 06454F20 06455070
06455190 064552E0 06455400 06455550 06455680 064557D0 064558F0 06455A40 06455BE0
00CCDFC0 00CCFAC0 00CD1A60 00CD16D0 00CD4D90 06738BD0 03828380 064D9FF0
0699D430 04090E10 064D9830 064D9620 064E8860 06486730'''.split()
RELOCATIONS = {
0x0A34D1F0: {0x28:0x011BC160,0x70:0x011ABD60,0x78:0x011ABCB0,0x1B0:0x06374D10},
0x0A38BCE8: {0x28:0x011BC7B0,0x70:0x06389180,0x78:0x01C793E0,0x188:0x06391B10},
0x0A38BEA8: {0x28:0x011BC7B0,0x70:0x06389180,0x78:0x01C79410,0x188:0x06391B10},
0x0A38C068: {0x28:0x011BC7B0,0x70:0x01C794C0,0x78:0x06390BB0,0x188:0x06391B10},
0x0A1BAA90: {0x70:0x019174A0},
0x0A1BAE00: {0x70:0x019168A0,0x90:0x0036E3F0},
0x0A3B7F98: {0x50:0x03F66D10},
}


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--source-root', type=Path, default=Path('D:/SkylineVice'))
    args = parser.parse_args()
    out = Path(__file__).resolve().parent
    repo = out.parents[2]
    spec = importlib.util.spec_from_file_location('lifetime_elf', repo/'tools/census/r52_u4/elf.py')
    if spec is None or spec.loader is None:
        raise RuntimeError('Cannot load source ELF helper')
    elf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    if hashlib.sha256(elf.m).hexdigest() != SHA:
        raise ValueError('ELF SHA mismatch; never translate addresses by guess')
    if Path(elf.ELF).resolve() != (args.source_root/'_decomp/ps5-retail/eboot.elf').resolve():
        raise ValueError('Unexpected source ELF path')
    eh = next(p for p in elf.PH if p[0] == 0x6474E550)
    va, off = eh[3], eh[2]
    assert elf.m[off:off+4] == b'\x01\x1b\x03\x3b'
    fdes = {}
    for i in range(struct.unpack_from('<I', elf.m, off+8)[0]):
        pc, rel = struct.unpack_from('<ii', elf.m, off+12+8*i)
        fde, start = va+rel, va+pc
        begin, size = struct.unpack('<iI', elf.read(fde+8, 8))
        assert fde+8+begin == start
        fdes[start] = start+size
    starts = sorted(fdes)
    cache = {}

    def containing(site):
        n = bisect.bisect_right(starts, site)-1
        if n < 0 or site >= fdes[starts[n]]:
            raise ValueError(f'No original FDE at {site:08X}')
        return starts[n], fdes[starts[n]]

    def instructions(site):
        a, b = containing(site)
        if a not in cache:
            cache[a] = list(elf.cs.disasm(elf.read(a, b-a), a))
        return a, b, cache[a]

    result: dict[str, Any] = dict(kind='static-world-publication-writer-evidence', runtime=RUNTIME,
                  research=RESEARCH, elf_sha256=SHA, runtime_observed=False,
                  production_borrow_issuer_exists=False, full_domain_coverage=False,
                  deadlock_safe_full_patch_plan_closed=False,
                  proof_status='partial-source-closure; implementation gate stays closed',
                  prerequisite_tasks=['t_44a1cac6','t_e2274ffd'],
                  related_source_contract='ecda5f54487479ff33ba51c188281cc2fa7e8438:docs/engine/native-world-resource-contract/README.md',
                  extractor_git_blob_sha256=hashlib.sha256(Path(__file__).read_bytes().replace(b'\r\n',b'\n')).hexdigest(),
                  source_hash_scope='raw export bytes; evidence spans are original binary bytes',
                  spans=[], entries=[], relocations=[], sources=[], missing_sources=[])
    for text in dict.fromkeys(SITES):
        site = int(text,16)
        a,b,decoded = instructions(site)
        idx = next((i for i,x in enumerate(decoded) if x.address == site),None)
        if idx is None:
            # Keep requested site and align back to original decoded instruction;
            # do not silently decode an arbitrary byte as an instruction start.
            idx = max(i for i,x in enumerate(decoded) if x.address <= site)
        span = decoded[max(0,idx-2):idx+5]
        start, end = span[0].address, span[-1].address+span[-1].size
        result['spans'].append(dict(requested=text, aligned=f'{decoded[idx].address:08X}',
            function_start=f'{a:08X}',function_end=f'{b:08X}',start=f'{start:08X}',end=f'{end:08X}',
            bytes=elf.read(start,end-start).hex(), instructions=[elf.fmt(x) for x in span]))
    for text,name in ENTRIES.items():
        site=int(text,16)
        a,b,decoded = instructions(site)
        if a != site:
            raise ValueError(f'{text} is not an FDE entry')
        window=[]
        length=0
        for ins in decoded:
            window.append(ins)
            length += ins.size
            if length >=5:
                break
        result['entries'].append(dict(va=text,name=name,function_end=f'{b:08X}',
            window=elf.read(site,length).hex(),length=length,
            instructions=[elf.fmt(x) for x in window],
            install_status='not-installed; full continuation/resource split not certified'))
    for point,slots in RELOCATIONS.items():
        for slot,target in slots.items():
            cell=point+slot
            actual=elf.q(cell)
            if actual != target:
                raise ValueError(f'RELA {cell:08X}: got {actual}, expected {target:08X}')
            result['relocations'].append(dict(address_point=f'{point:08X}',slot=f'{slot:X}',
                cell=f'{cell:08X}',target=f'{actual:08X}'))
    for text in dict.fromkeys(SOURCES):
        p=args.source_root/f'target/pseudoc/{text[:2]}/{text}.c'
        if not p.exists():
            result['missing_sources'].append(str(p.relative_to(args.source_root)))
            continue
        data=p.read_bytes()
        lines=data.decode('utf-8',errors='replace').splitlines()
        result['sources'].append(dict(path=str(p.relative_to(args.source_root)),
            sha256=hashlib.sha256(data).hexdigest(),lines=len(lines),header=lines[:8]))
    result['missing_source_original_functions'] = []
    seen_missing = set()
    for missing in result['missing_sources']:
        requested = int(Path(missing).stem, 16)
        a, b, decoded = instructions(requested)
        if a in seen_missing:
            continue
        seen_missing.add(a)
        result['missing_source_original_functions'].append(dict(
            requested=f'{requested:08X}', function_start=f'{a:08X}', function_end=f'{b:08X}',
            bytes=elf.read(a,b-a).hex(), sha256=hashlib.sha256(elf.read(a,b-a)).hexdigest(),
            decoded_end=f'{decoded[-1].address+decoded[-1].size:08X}' if decoded else None,
            instructions=[elf.fmt(x) for x in decoded],
            scope='original FDE bytes, not a read of nonexistent pseudo-C; linear decode not full CFG proof'))
    result['alternate_queue_table'] = []
    for i in range(6):
        cell = 0x09ED2950 + 0x20*i
        result['alternate_queue_table'].append(dict(
            va=f'{cell:08X}',bytes=elf.read(cell,0x20).hex(),
            header_index=elf.d(cell),job_type=elf.d(cell+4),
            mode=elf.q(cell+8),callback_a=f'{elf.q(cell+0x10):08X}',
            callback_b=f'{elf.q(cell+0x18):08X}'))
    result['review'] = dict(independent='Reviewer-Claude, read-only original ELF',
        corrections_applied=['additional06454820 queue route and type66 records',
            'guest TLS fs:-418 record identity', 'scheduled0626DBD0 retirement',
            'independent032E6050 dependency rebind', 'work-index sort ABI',
            'preserve six meaningful names', 'CAS widths/order and entry relocation notes'],
        review_limit='prior121 spans/47 entry windows/20 slots verified; additions locally re-extracted, not second full review',
        reviewer_branch_correction='ELF019175F2 call06454820 rejoins019175A3 then always jumps01917610; not alternative instead of01917610')
    # The canonical numeric values are verified independently of pseudo-C names.
    result['callback_stores']=[dict(slot=f'{slot:08X}',site=f'{site:08X}',target=f'{target:08X}')
        for slot,site,target in [(0xBF8F988,0x652B736,0x2A5920),(0xBF8F9A0,0x652B73D,0x2A5880),
                                 (0xBF8F9C0,0x652B752,0x2A5360),(0xBF8FA00,0x652B759,0xA6B540)]]
    result['limits']=[
        'No race was observed and static configured edges do not prove all-mode ordering.',
        'No complete safe mixed CPU/resource continuation is supplied by an entry fingerprint.',
        'No guessed generation, copied pointer vector, semaphore shape or pool lock is a source borrow.',
        'Gate remains false until picker seal, pre-kick scheduling and complete mixed writer/retire ownership are supplied.',
        'Source hashes pin exports, not decompiler correctness; use selected ELF instructions for load-bearing widths/ordering.',
    ]
    result['counts']=dict(contracts=len(CONTRACTS),entry_requests=len(result['entries']),
        selected_spans=len(result['spans']),slot_relocations=len(result['relocations']),
        source_files=len(result['sources']),missing_sources=len(result['missing_sources']))
    with (out/'contracts.tsv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n'); w.writerow(FIELDS); w.writerows(CONTRACTS)
    with (out/'hook-plan.tsv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(FIELDS)
        for row in result['entries']:
            w.writerow([row['name'],row['va'],'guest SysV; exact semantic ABI in README/contracts',
                'shared entry scope REQUEST, not installed', 'must precede first relevant mutation/read',
                'outer continuation plus actual children/abort', 'same native domain; inherited nesting',
                'parent named version resolver; no caller arms',
                'evidence.json entries:'+row['va']+' bytes='+row['window'],
                'original FDE complete-entry window only; safe whole-body replay NOT certified'])
    with (out/'names.tsv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(['va','name','kind','comment'])
        for row in result['entries']:
            preserved = PRESERVE_NAMES.get(row['va'], row['name'])
            w.writerow([row['va'],preserved,'function',
                'Static role/alias: '+row['name']+'. Preserve existing meaningful names; apply role as repeatable comment. Source-domain map t_37f7eab5; '+row['install_status']])
    (out/'evidence.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result['counts'],indent=2))

if __name__ == '__main__':
    main()
