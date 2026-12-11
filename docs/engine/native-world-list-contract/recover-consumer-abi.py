"""Read-only ELF evidence extraction for t_b41a619e; not a runtime test.

Run from the private worktree:
  python docs/engine/native-world-list-contract/recover-consumer-abi.py --source-root D:/SkylineVice --output docs/engine/native-world-list-contract/constructor-evidence.json

No target code, IDA database, installer, compiler, test or title is executed.
Only --output and optional --hook-plan paths are written. Includes selected
exact bytes and disassembly; this is not full transitive/lifetime proof.
Use --hook-plan docs/engine/native-world-list-contract/consumer-hook-plan.tsv
to regenerate the companion installer request table. Requires the historical
ed3e0a2b git object for decoder data only; it is never merged.
"""
from pathlib import Path
import argparse
import csv
import hashlib
import importlib.util
import json
import subprocess
import io

BASE = '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
# Selected instruction-start spans, some ending inside a final instruction.
# They are evidence fingerprints, NOT patch windows. Parent must independently
# decode whole stolen instructions; queued callback fingerprints are not detours.
SPANS = [
 (0x011812D6,0x011812F2),(0x01493966,0x01493970),
 (0x0117BDDE,0x0117BDE6),(0x011ABD8B,0x011ABDA5),
 (0x003E85D0,0x003E85F0),(0x003E8C1F,0x003E8C2B),
 (0x003E9BFA,0x003E9C13),(0x003EC416,0x003EC421),
 (0x003EC7F8,0x003EC803),
 (0x000AF6ED,0x000AF6F6),(0x000B2347,0x000B2350),(0x000B424D,0x000B4256),
 (0x028ACFD0,0x028ACFDD),(0x06738BD0,0x06738BD9),(0x0673A640,0x0673A647),
 (0x0672F852,0x0672F866),(0x067330F2,0x067331C7),
 (0x019176E6,0x01917710),(0x01917BE8,0x01917C08),
 (0x01917CEA,0x01917D0A),(0x01917EEE,0x01917F0E),
 (0x011FD550,0x011FD563),(0x011FD5B7,0x011FD5F9),
 (0x01201180,0x01201193),(0x012011E7,0x01201229),
 (0x011FC4E5,0x011FC4F8),(0x011FC54C,0x011FC58E),
 (0x011FD3C0,0x011FD3D0),(0x01200FF0,0x01201000),(0x011FC350,0x011FC360),
 (0x011F9F10,0x011F9F20),(0x044960C0,0x044960C3),
 (0x0851FCC0,0x0851FDDB),(0x0032AC35,0x0032ACA1),
 (0x08BD278D,0x08BD27C8),(0x08BD3BB5,0x08BD3BC0),
 (0x003E7D35,0x003E7D54),(0x06391B10,0x06391B60),
 (0x0854807D,0x08548086),(0x085480CB,0x085480DB),
 (0x028ACBE5,0x028ACCA5),(0x0149394A,0x01493969),
 (0x01181261,0x011812F2),(0x064C3DD3,0x064C3DE3),
 (0x064C3F54,0x064C3F64),(0x064C4003,0x064C4013),
 (0x063718D7,0x063718E7),(0x0310DEE9,0x0310DEEE),
 (0x06048F6F,0x06048F74),(0x0604A19E,0x0604A1A3),
 (0x0627E283,0x0627E28A),(0x064FE7CD,0x064FE7D2),
 (0x08BBEF53,0x08BBEF5A),(0x0854926F,0x08549274),
 (0x06547377,0x0654737C),(0x0654D2A0,0x0654D2A5),
 (0x0851E48D,0x0851E492),(0x021BB603,0x021BB610),
 (0x021BAFE2,0x021BAFE7),
]
SOURCES = ['00/003E85D0.c','01/01180F50.c','01/01493920.c','01/011ABD60.c',
 '01/0117B9F0.c','06/064C2D20.c','02/028AC9A0.c','06/06733030.c',
 '03/03D22300.c','01/01917610.c','01/011FD3C0.c','01/01200FF0.c',
 '01/011FC350.c','01/011F9F10.c','00/003E77F0.c','06/0638CCD0.c',
 '06/06391B10.c','06/06047E50.c','06/06542BA0.c','08/08547EE0.c',
 '06/0654D070.c','08/0851E320.c','00/00329E30.c','06/0650A360.c']

def main():
    p=argparse.ArgumentParser()
    p.add_argument('--source-root',required=True,type=Path)
    p.add_argument('--output',required=True,type=Path)
    p.add_argument('--hook-plan',type=Path)
    args=p.parse_args()
    repo=Path(__file__).resolve().parents[3]
    module_path=repo/'tools/census/r52_u4/elf.py'
    spec=importlib.util.spec_from_file_location('consumer_elf',module_path)
    if spec is None or spec.loader is None:
        raise RuntimeError(f'Cannot load ELF reader {module_path}')
    elf=importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    expected_path=args.source_root/'_decomp/ps5-retail/eboot.elf'
    if Path(elf.ELF).resolve()!=expected_path.resolve():
        raise ValueError('ELF helper source path does not match --source-root')
    digest=hashlib.sha256(elf.m).hexdigest()
    if digest!=SHA:
        raise ValueError(f'Unsupported ELF SHA256 {digest}; no address translation guessed')
    data={'kind':'read-only-static-evidence','base':BASE,'elf_sha256':digest,
          'extractor_sha256':hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
          'reader_sha256':hashlib.sha256(module_path.read_bytes()).hexdigest(),
          'runtime_observed':False,'tests_builds_boots_executed':False,
          'resolved_joins':['003E85D0 two-input ABI and constructor','028ACFD0 matching type30 payload class'],
          'open_joins':['heterogeneous preceding nodes','resource key publication/lifetime','CPU producer writer-side fence','original profile admission scheduling'],
          'full_consumer_contract_closed':False,
          'spans':[], 'relocations':{},'sources':{},'missing_sources':[]}
    for a,b in SPANS:
        data['spans'].append({'start':f'{a:08X}','end':f'{b:08X}',
          'bytes':elf.read(a,b-a).hex(),
          'instructions':[elf.fmt(i) for i in elf.dis(a,b-a)]})
    tables=[(0x0A34D1F0,[0x30,0x140,0x1A8]),
            (0x0A1C60E0,[0,8,0x10,0x18,0x20]),(0x0A1C57B0,[0,8,0x10]),
            (0x0A38BEA8,[0x188]),(0x0A38BCE8,[0x188])]
    for table,offsets in tables:
        for offset in offsets:
            site=table+offset
            data['relocations'][f'{site:08X}']={
              'address_point':f'{table:08X}','slot_offset':f'{offset:X}',
              'target':f'{elf.q(site):08X}','rela':site in elf.REL}
    # Historical decoder data only: never merge its runtime or call it installed.
    raw=subprocess.check_output(['git','show','ed3e0a2b:docs/engine/world-draw-path/E2.tsv'],cwd=repo,text=True,encoding='utf-8')
    candidates=[r for r in csv.DictReader(io.StringIO(raw),delimiter='\t') if r['slot']=='6']
    data['candidate_address_points']=len(candidates)
    data['candidate_unique_targets']=len({r['target'] for r in candidates})
    data['candidate_relocation_mismatches']=[r for r in candidates if elf.q(int(r['vtable'],16)+0x30)!=int(r['target'],16)]
    for rel in SOURCES:
        path=args.source_root/'target/pseudoc'/rel
        if path.exists(): data['sources'][f'pseudoc/{rel}']=hashlib.sha256(path.read_bytes()).hexdigest()
        else: data['missing_sources'].append(f'pseudoc/{rel}')
    path=args.source_root/'target/rmap/shader/dec/0851E830.c'
    if path.exists(): data['sources']['rmap/shader/dec/0851E830.c']=hashlib.sha256(path.read_bytes()).hexdigest()
    data['phase_formula']={'buffer_index':'i32[0E6B6FEC]', 'slot_index':'u32[phase+0x0C]',
      'record':'qword[0D4B61A8 + 0x548*buffer_index + 0x210 + 24*slot_index]',
      'list_offset_decimal':{'69':280,'70':320,'71':360},
      'queue_view':'u32[qword[qword[0E6B70A0]+0x520]+0x8C]'}
    hooks=[
      ('WorldVisibilityJob69','queued-callback',0x011FD3C0,16,'RunVisibilityComputePhaseJob_69','register exact VA; no entry patch'),
      ('WorldVisibilityJob70','queued-callback',0x01200FF0,16,'RunVisibilityComputePhaseJob_70','register exact VA; no entry patch'),
      ('WorldVisibilityJob71','queued-callback',0x011FC350,16,'RunVisibilityComputePhaseJob_71','register exact VA; no entry patch'),
      ('WorldDeferredJob67','queued-callback',0x011F9F10,16,'','separate real queue edge; owner not supplied by69-71'),
      ('RenderJobWorkerCallJobBody','existing-hook',0x08BD23B0,15,'','reuse dispatcher; parent owns installation'),
      ('RenderJobWorkerContextProloguePlus18','existing-hook',0x08BD1FE9,7,'RenderJobWorkerContextPrologue+0x18','reuse no-context prologue'),
      ('RenderJobWorkerJobBodyReturn','existing-hook',0x08BD23BF,15,'','reuse existing mixed-tail bypass'),
      ('CaptureLiveMountedFxdbLogicalSize','existing-hook',0x0854807D,9,'','existing loader owner; not a new patch'),
      ('HandOffLiveMountedFxdbReadResult','existing-hook',0x085480CB,16,'','existing hook spans prefix; do not independently replay'),
      ('WorldCompositeProxySlot6','abi-evidence',0x003E85D0,16,'ProxyDrawCompositeScopedResources','void(self,DrawParams); not stock-safe'),
      ('WorldTypedResourceTypeId','abi-evidence',0x0673A640,7,'','u32(payload), type30; not resource readiness'),
      ('WorldTypedResourceAssign','abi-evidence',0x06738BD0,9,'','payload+8=qword[source+10]; writer00CCB2C0 via00CCDFC0 joined; CPU exclusion still open'),
      ('WorldPhaseRecordTable','global',0x0D4B61A8,0,'','indexed by render bank and phase slot'),
      ('RetailRenderThreadBufferIndex','global',0x0E6B6FEC,0,'RetailUpdateThreadBufferIndex+4','signed render bank; not update bank at+0'),
      ('RenderJobQueue','global',0x0E6B70A0,0,'','queue pointer cell'),
      ('g_RetailTechniqueGroupCount','global',0x0E3F2080,0,'','u32 count; plain store after complete row'),
      ('g_RetailTechniqueGroupRows','global',0x0E3F2090,0,'','20*u32 per0x50-byte row'),
    ]
    data['hook_requests']=[{'name':name,'kind':kind,'va':f'{va:08X}',
       'bytes':elf.read(va,n).hex() if n else '', 'alias':alias,'requirement':note}
       for name,kind,va,n,alias,note in hooks]
    if args.hook_plan:
        args.hook_plan.parent.mkdir(parents=True,exist_ok=True)
        with args.hook_plan.open('w',encoding='utf-8',newline='') as f:
            writer=csv.DictWriter(f,fieldnames=['name','kind','va','bytes','alias','requirement'],delimiter='\t',lineterminator='\n')
            writer.writeheader()
            writer.writerows(data['hook_requests'])
    args.output.parent.mkdir(parents=True,exist_ok=True)
    args.output.write_text(json.dumps(data,indent=2)+'\n',encoding='utf-8')
    print(json.dumps({k:data[k] for k in ['elf_sha256','candidate_address_points','candidate_unique_targets','candidate_relocation_mismatches','missing_sources','full_consumer_contract_closed']},indent=2))

if __name__=='__main__': main()
