"""Freeze source-pinned queues for task t_772cce38, without importing runtime code.
Run from the repository using Python 3.11+. Inputs are the task's pinned ref inventory.
"""
from collections import defaultdict, Counter
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import struct
import subprocess

ROOT = Path(__file__).resolve().parents[4]
D = ROOT/'target/metadata-reconciliation-t_772cce38'
DOC = ROOT/'docs/engine/metadata-reconciliation-2026-12-11'
ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'

def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)

def main():
    DOC.mkdir(parents=True, exist_ok=True)
    sources = json.loads((D/'queue-inventory.json').read_text())
    for path in git('ls-files', '*names*queue*.tsv').decode().splitlines():
        if path.startswith('crates/'):
            blob = git('rev-parse', 'HEAD:'+path).decode().strip()
            sources.append(dict(path=path,blob=blob,refs=['refs/heads/main'],tips=[git('rev-parse','HEAD').decode().strip()]))
    old = {
        '2fadb776dac73f1acf5a24da86e9b89ca96c1181': 'Superseded by superset 915097f87234fe4e77f41b048f4a6aa684572739',
        'f0028e064de222f50aa7415ad0cd612d7661e15f': 'Superseded by superset 91f25a3834850960fa35f03bc9c93decf13badba',
        '4895b676eaa43f82575158db710db1bc720f3ed5': 'Superseded by corrected capture-seal 9a0d7d4b5b1ce94f8715e81e372e1094ec678321',
    }
    # Reject narrower/wrong-domain earlier interpretations, not just later spellings.
    reject = {
        (0x000AF2A0,'RunFilteredProxyDrawList'): 'Unresolved incompatible role against existing compute dispatch flush; needs independent full-body review',
        (0x064C2BF0,'BeginWorldListPublication'): 'Later capture-seal source-fill dispatcher evidence preferred',
        (0x064C2D20,'FillType35WorldLists'): 'Later source-fill evidence preferred',
        (0x03F66D10,'PostRenderDrainCpuAndRetire'): 'Later exact counters/conditional PtFx callback; retirement overclaim',
        (0x032E6050,'RebindProxyDependencyHandle'): 'Later source-handle exchange name preferred',
        (0x05C707C0,'BuildCompositeSourceRecordArrays'): 'Later whole-body effect/material builder evidence preferred',
        (0x06733030,'CreateProxyResourceIdentityExtension'): 'Wrong proxy domain; constructor proves WorldRegistry Type30 receiver',
        (0x06738BD0,'PublishProxyResourceExtensionIdentity'): 'Type30 qword assignment, not proxy identity publication',
        (0x0673A640,'GetProxyResourceExtensionTypeId'): 'Type30 getter, not proxy slot identity',
        (0x0384B53D,'PO20_MenuPostfxComputeDispatch'): 'Later output-init evidence: gate controls setup, not dispatch',
    }
    rows = defaultdict(list); ledger=[]; source_index={}
    for source in sorted(sources,key=lambda s:(s['path'],s['blob'])):
        path, blob = source['path'],source['blob']
        raw = git('cat-file','blob',blob)
        origin = git('log','-1','--format=%H',source['tips'][0],'--',path).decode().strip()
        sid = blob[:12]
        # Different paths can share blobs: path is always retained in the source index.
        sid = hashlib.sha256((path+'\0'+blob).encode()).hexdigest()[:12]
        snap = DOC/'sources'/(sid+'.tsv'); snap.parent.mkdir(exist_ok=True)
        snap.write_bytes(raw)
        source_index[sid]=dict(source,source_commit=origin,sha256=hashlib.sha256(raw).hexdigest(),snapshot=snap.relative_to(ROOT).as_posix())
        records=list(csv.DictReader(io.StringIO(raw.decode('utf-8-sig')),delimiter='\t',quoting=csv.QUOTE_NONE))
        for line,r in enumerate(records,2):
            v=next((r[k] for k in ('va','address','ea','elf_va') if k in r),'')
            nm=r.get('name',''); note=r.get('comment',r.get('repeatable_comment',''))
            base=dict(source_id=sid,source_path=path,blob=blob,source_commit=origin,line=line,va=v,name=nm,kind=r.get('kind',''),comment=note)
            reason=''
            if 'renderer-decomp/' in path and v == '00000000' and r.get('kind') == 'comment':
                reason='Historical non-address RendererContext field-map note, excluded by r340; no IDA type or symbol applied';base['status']='historical-non-address-layout'
            elif 'renderer-decomp/' in path:
                reason='Historical r340 receipt: 383 exact names, 76 preserved aliases, BeginRenderPhaseJob at 011E6BB0 rejected; do not replay'
                base['status']='already-present-r340' if not (v=='011E6BB0' and nm=='BeginRenderPhaseJob') else 'blocked-known-rejection'
            elif blob in old:
                reason=old[blob]; base['status']='superseded'
            elif path == 'docs/engine/native-post-implementation/names-queue.tsv' and v == '01FED3A0':
                reason='Later integrated lifecycle evidence joins selected exposure producer; older remains-unjoined assertion superseded';base['status']='superseded-role'
            elif 'boundary-coverage/r440a' in path:
                reason='Blocked: rows explicitly claim 1.002; companion 1.0 claim conflicts; requires independent build mapping';base['status']='blocked-wrong-build'
            elif not re.fullmatch(r'(?:0x)?[0-9A-Fa-f]{6,8}',v):
                reason='Not a valid retail ELF VA; layout/non-address metadata not applied';base['status']='blocked-non-address'
            elif (int(v,16),nm) in reject:
                reason=reject[int(v,16),nm];base['status']='superseded-role'
            else:
                base['status']='queued'
                base['va']=f'{int(v,16):08X}'
                rows[int(v,16)].append(base)
            base['reason']=reason
            ledger.append(base)
    data=(ROOT/'_decomp/ps5-retail/eboot.elf').read_bytes()
    assert hashlib.sha256(data).hexdigest()==ELF_SHA
    phoff,=struct.unpack_from('<Q',data,0x20)
    size,n=struct.unpack_from('<HH',data,0x36)
    loads=[p for i in range(n) if (p:=struct.unpack_from('<IIQQQQQQ',data,phoff+i*size))[0]==1]
    manifest=[]
    for va, group in sorted(rows.items()):
        load=next((p for p in loads if p[3]<=va<p[3]+p[6]),None)
        if load is None:
            for r in group:r.update(status='blocked-unmapped',reason='No canonical ELF PT_LOAD mapping')
            continue
        _,flags,offset,start,_,filesz,memsz,_=load
        delta=va-start
        entry=dict(va=f'{va:08X}',flags=flags)
        if delta<filesz:
            entry.update(kind='file',offset=offset+delta,stock=data[offset+delta:offset+delta+min(16,filesz-delta)].hex())
        else:
            entry.update(kind='bss',size=min(8,memsz-delta),stock='')
        # One concise source-qualified note per role; exact original text remains in snapshots.
        requests=[]
        by_role=defaultdict(list)
        for r in group:by_role[(r['name'],r['comment'])].append(r)
        for (name,comment),rs in by_role.items():
            requests.append(dict(name=name,comment=comment,sources=sorted({r['source_id'] for r in rs}),kinds=sorted({r['kind'] for r in rs})))
        preferred = {0x06733030:'FindOrCreateWorldType30Extension', 0x06738BD0:'AssignWorldType30ExtensionKey', 0x0673A640:'GetWorldRegistryExtensionType30', 0x0A1C60E0:'WorldRegistryExtensionType30Vtable', 0x0C1501D4:'WorldRegistryExtensionType30Id'}
        if va in preferred:
            requests.sort(key=lambda q:q['name'] != preferred[va])
        entry['requests']=requests
        manifest.append(entry)
    result=dict(sha256=ELF_SHA,rows=manifest,source_index=source_index)
    (D/'manifest.json').write_text(json.dumps(result,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    (D/'proposal-ledger.json').write_text(json.dumps(ledger,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    (DOC/'sources.json').write_text(json.dumps(source_index,indent=2,ensure_ascii=False)+'\n',encoding='utf-8')
    print(dict(source_versions=len(sources),input_rows=len(ledger),anchored_addresses=len(manifest),dispositions=dict(Counter(r['status'] for r in ledger))))

if __name__=='__main__':main()
