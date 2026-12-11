"""Read-only ELF/source receipt collector. Does not install or execute title code.
Run from the private worktree with py -3.12; outputs only beside this file.
Fingerprints are evidence, not authorized installer windows or native receipts.
"""
from pathlib import Path
import argparse
import bisect
import csv
import hashlib
import importlib.util
import json
import struct
import subprocess
import sys
from typing import Any

# Evidence extraction must not modify the helper tree with import caches.
sys.dont_write_bytecode = True

BASE = 'ad41f54bd6963b2787b418fe6395796be947c1e5'
RUNTIME = '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
FIELDS = 'owner site receiver operation publication last_cpu_use writer_exclusion native_interface evidence proof_limit'.split()
# This table owns the semantic boundary. Each row is a REQUIRED operation, not an installed API.
CONTRACTS = [
('instance-copy','00C7CAE0','RDI new I; RSI source I; 38-byte shell',
 'copy dictionary and packed list as BORROWED; copy 24-byte remap rows; clone every 40-byte P; set I+30 bit2',
 'before first borrowed link/copy; source and its positive aux pointers remain live through capture',
 'each copied constant byte/tag retain/remap element; caller map publication follows',
 'inherited source admission before allocator/tag locks',
 'publish_instance(CopyBorrowed, source publication, owned row inputs, source catalogue leases)',
 '00C7CC57 row copy;00C7CC8C borrowed flag;00C7CD8A remap copy',
 'same vptr as owning mode; no dictionary/list retain; native receipt not present'),
('instance-owned-cache','00C7D030','RDI variant cache; ESI policy; RDX source group',
 'hash selected per-effect policy; shared lookup; unlock; exclusive lookup again; build rows; publish result or null',
 'before source metadata reads/cache lookup; new I initially dictionary/list=0 and borrowedbit=0',
 'second lookup/publication; discard duplicate/partial I via00C88D30 before gate release',
 'source admission before cache+20 reader/exclusive gate; no reverse acquisition',
 'publish_instance(OwnedVariant, exact cache key, original effect selection, ordered row receipts)',
 '00C7D030 full FDE;00C7DA61 effect row factory;00C7DCxx cache output',
 'cache hit is an existing identity not a new generation; arbitrary policy rewriting not authorized'),
('placed-group','00AA7C90','actual drawable group I and DAT resource map',
 'place dictionary/I+10/list; install mounted textures; zero remap; set dictionary scope; place every P; restore scope',
 'before relocated dictionary/list/row publication',
 'placement scope restore after P processing; dictionary parent/list remain independently owned',
 'source admission plus actual DAT/mount owner; not reconstructed renderer TLS',
 'publish_instance(PlacedOwned, mounted dictionary receipt, resource-map receipt, ordered row receipts)',
 '00AA7C90 original FDE;0854A590;00C90030;003A2900',
 'loaded owned links are distinct from the null links of fresh00C7D030; retain existing mount identity'),
('row-copy','00C819C0','RDI source P; RSI new P',
 'copy u16 P+3A CPU bytes; rebase constant pointer prefix and texture pointer interior; retain each negative nonzero tag by20hex; clear P+18/P+28/P+30; prebuild',
 'before CPU memcpy/any tag increment',
 'all rebases/tag increments complete then prebuilt ranges',
 'source admission before tag lock; retain positive view from its real source owner',
 'publish_row(Copied, E/D publication, owned constant bytes, exact tagged/positive/default texture leases)',
 '00C81Axx;00C81ACF;00C81BCx;00C7DE90',
 'P+28 zero does NOT retain source-created positive aux views; no copy of raw CPU pointers into GPU payload'),
('row-initialize','03949320','RDI P; RSI E; DL defer-prebuild',
 'allocate D.u16+6 bytes; zero block; build constant prefix and texture tail; apply metadata defaults/flags; optional prebuild; named texture bind',
 'before E/D read and CPU product publication',
 '00C7E6E0 return after optional00C7DE90',
 'effect readiness/catalogue borrow plus writer admission',
 'publish_row(Initialized, mounted readiness, defaults initialized spans, texture selections)',
 '03949320;03948E30 allocates40-byte row;00C7D030 selects factory',
 'prebuild-disabled branch has no P+30 publication; constructor zeroing alone is not texture readiness'),
('row-replacement','07D13BD0','instruction in07D13480; I+10[ordinal]',
 'build replacement by03948E30; copy hash AND kind members from SOURCE row; teardown old CLONE-owned copied row02C286B0; free copied40-byte row; store replacement',
 'before old-row teardown; prepare new receipt before irreversible CPU free',
 '07D13BD0 replacement store; subsequent setters can still mutate new row',
 'same source transaction; do not reacquire under map/cache lock',
 'replace_row(exact instance generation, ordinal, expected old row publication, new row publication)',
 '07D13ADE;07D13B5C;07D13BA9;07D13BB6;07D13BD0',
 '07D13BD0 is NOT an FDE entry; no whole mixed-body gateway'),
('standalone-row-copy','089F5920','record+20 embedded P or dedicated object row; not I+10',
 'three copy arms use selected source row; two member-copy sweeps;02C26D90 also copies dedicated obj+380;03507B50 initializes globalBF20EB0',
 'before source lookup/copy and destination publication; callback result remains protected',
 'actual record/dedicated-owner retire, not an invented instance ordinal',
 'inherited producer/source scope; record callbacks need parent reentrancy proof',
 'publish_row(RowOwner::TaskRecord|Dedicated|Global, actual owner publication, initialized row/resource inputs)',
 '089F5B7C/5C36/5CE9;02C27C8B;03508477;089F673D;0699E79E',
 'same row primitive serves standalone callers; CPU scheduler issuer still belongs to parent'),
('nondeleting-instance','02C28560','RDI I; vtable0A295B20+0',
 '02C286B0 and free each P; same mode-controlled dictionary/list/remap/table cleanup as deleting slot; DO NOT free I shell',
 'before vptr/first resource write; exact owner mode and source admission',
 'final table disposal; enclosing DAT/owner separately owns shell',
 'inherited source transaction before resource locks',
 'retire_instance(exact publication, ShellDisposition::Keep)',
 '0A295B20 relocation;02C28593;02C285A0;02C28560 full FDE',
 'no direct caller is not unreachable: vtable slot0 is independent ingress'),
('row-member-copy','00C78390','RDI destination P; ESI one-based member; RDX source P; ECX member',
 'require equal kind; kind3 copies sized numeric member and whole prebuilt constant range; kind0 retains new tag before old drop then writes source lane',
 'before retain/copy; pin both E/D shapes and row versions',
 'numeric/range or semantic suffix update',
 'inherited admission before tag lock; backingdrop after unlock',
 'copy_member(row receipts, original member identities, exact owned bytes/resource leases)',
 '00C78390;00C784E9;00C78691',
 'kind3 prebuilt write has no epoch COW in this primitive; native must pin immutable previous bytes'),
('row-constant-set','00C7C950','RDI P; ESI one-based member; RDX bytes; RCX available length',
 'derive kind size and offset; copy min(available, metadata size); if prebuilt epoch!=0 retire+allocate+copy full range else patch range in place',
 'before CPU member store; coherent row/range publication',
 'last exact initialized byte copied; old range remains leased',
 'writer before range allocator/retire lock',
 'update_constants(row generation, member, initialized source span)->new content publication',
 '00C7C950;0854A2A0;0854A410',
 'cannot treat allocation lifetime alone as content lifetime; retain untouched bytes and original min-length'),
('row-texture-set','00C7EF10','RDI P; ESI texture ordinal; EDX kind; RCX view',
 'only kind0: publish input lane; optional lookup-to-tag then retain20hex; release old tag; COW stamped suffix and write semantic slot',
 'before first lane write, not only old decrement',
 'suffix mapping write or original no-suffix branch',
 'writer before tag locks; release before backingdrop',
 'update_texture(row receipt, semantic ordinal, coherent view/backing/content lease)',
 '00C7EF46;00C7EF68;00C7F0CA;full00C7EF10',
 'order differs from00C78390; positive/null/tagged/default distinct; sampler is not reservation'),
('named-texture-bind','00C7E6E0','P and effect member metadata; shared named lookup',
 'select named bindings; publish lane then tag retain/old drop; COW semantic suffix on nonzero epoch',
 'before shared lookup/source pointer reads',
 'each selected lane/suffix completed in original member order',
 'source admission and catalogue lease before tag lock',
 'bind_named_textures(row receipt, readiness, selected lookup publications)',
 '00C7EC8D;00C7ECAF;00C7EECE;full00C7E6E0',
 'miss/FF/kind mismatch leave original fields; cannot infer null replacement'),
('bulk-texture-update','00C802A0','P plus original typed binding/hash input',
 'resolve member/hash branches; mutate texture lanes; retain/drop tag references; update prebuilt semantic suffix',
 'before selected lane/ref mutation',
 'actual updated semantic mapping and original continuation',
 'writer before tag lock',
 'update_texture_members(row receipt, original selectors, native resource receipts)',
 '00C800B0 calls00C802A0;00C80557;00C81917',
 'mixed lookup/numeric recipe retained as original-byte footprint; full translation is engineering work'),
('prebuilt-create','00C7DE90','RDI P; E=[P]; D=[E]',
 'if E3F5360==1 and D[0]|E[CFD]!=0: allocate16*(D[0]+bool suffix) records; copy D.u16 sizes; zero4*E[CFD] suffix then fill selected semantic indices',
 'record pointer stored before contents; publication ready only after complete per-range writes',
 'last copy/default/texture-derived semantic write',
 'source writer; bitmap allocation is not content-readiness barrier',
 'publish_constant_ranges(row generation, ordered initialized byte spans, semantic binding suffix)',
 '00C7DE90 full FDE;constants D+18;selector D+8;defaults D+10',
 'record epoch starts0; zero-byte constant does not reserve bytes; never copy console descriptor arithmetic'),
('prebuilt-retire','0854A2A0','RDI address; RSI u64 epoch; RDX byte count',
 'compare unsigned epoch to zeroextended u32(frame-3); old releases ceil(bytes/16); newer appends32-byte address/epoch/bytes/16 to bounded-age bucket',
 'before reuse authorization or queue append',
 'bitmap OR or bucket append and unlock',
 'source writer before E3F5300; no GPU wait under CPU admission',
 'unpublish_range(exact range generation, content version, completion lease set)',
 '0854A2B7;0854A2F2;0854A37A..388;0198943F drain',
 'epoch age/bitmap/ring are NOT native CPU/GPU completion receipts'),
('prebuilt-consume','002EBB00','selected P/material and mounted effect pass',
 'read P+30 records and stamp epochs on selected bind paths; numeric constants and trailing semantic suffix are different consumers',
 'capture under source lifetime before deferred record; native binding no stock pass-layout reads',
 'owned native material plan capture; recording/completion leases continue',
 'borrow issuer from parent scheduling contract, not fabricated here',
 'capture_material(row publication, mounted readiness)->owned constants+coherent view leases',
 '002EBB00 original FDE;native_geometry/world_material.rs at pinned runtime',
 'stock renderer context not replayed; existing epoch writes are not publication/CPU-retire proof'),
('semantic-suffix-refresh','0854A0C0','RDI P with P+30 and E+CFD nonzero',
 'rebuild zeroed4*E[CFD] scratch from current texture selections; if saved epoch nonzero CAS it to0; only winning CAS retires old/allocates/copies replacement; failedCAS exits; epoch0 copies existing',
 'before raw texture/table/suffix reads and before epochCAS',
 '0854A27B exact suffix memcpy or failedCAS no-copy return',
 'source writer; CAS does not synchronize unsynchronized foreign texture writers',
 'refresh_semantic_bindings(row publication, ordered view leases, expected range content version)',
 '0854A224 CAS;0854A24A retire;0854A252 allocate;0854A263/267 publication;0854A27B copy',
 'cannot use CPU epochCAS as owner-issued generation/readiness; preserve failedCAS behavior'),
('aux-producer','01404490','RDI E+C88 metadata; RSI E+C90; RDX texture; ECX semantic; R8 scratch; R9 u8 count',
 'metadata bit40 plus dimension compatibility chooses base view/default white-array or new sampled alias; append new alias including null and increment u8 count',
 'before derived view creation and raw scratch append',
 'placement copies scratch prefix to owned P+28 header/rows before count publication',
 'source admission before view/transient-slot owner',
 'derive_sampled_view(row publication, backing lease, exact normalized subresource/format/dimension request)',
 '0140455B;0140456x;0854B067/B0B4/B7A8;0854BBxx',
 'no append for reused/default view; u8 count/holes preserved; source base view itself still needs lease'),
('placed-aux-list','0854A590','RDI P; RSI DAT map',
 'resolve textures via callback; call01404490 on three arms; named bind; set P+28=0; if u8 tempcount allocate16-byte header/8*count rows and publish count; allocate prebuilt',
 'protect original P/resources across lookup, scratch and header publication',
 'ordered row copy then header+4 count; subsequent00C7DE90',
 'same placement transaction; no raw scratch/Vec used as a lease',
 'publish_aux_list(row generation, ordered optional AuxPublications, exact count)',
 '0854AE97/B75D callback;0854BB01 named bind;0854BBxx list stores',
 'actual later nonzero writer, disproves constructor-zero exclusion; placement header publication is not request completion'),
('placed-row-layout','0854A590','serialized P+0 hash,+4 meta tag,+20 layout; actual DAT map',
 'resolve E by hash with default-effect fallback; compare serialized layout; mismatch reinitialize03949320 withdefer1 and migrate members; restore savedP+38word/P+3Cdword; match retains DAT CPU block and stores selected views in place',
 'before layout/pointer fixups and optional heap replacement',
 'migration/view selection and later aux/range publication',
 'DAT/mount and row source protection before CPU/layout reads',
 'publish_row(RowOwner, actual DAT placement, matched|migrated initialized spans, exact allocator disposition)',
 '0854A69A fallback;0854A9D6..9F1;0854A9E7;0854B1CF;0854B7BC',
 'P+20 serialized layout is not initialized by runtime init/copy; DAT-interior free routes through title owns/AMPR rules, not host free'),
('sampled-view-create','01BCA490','RDI backing; RSI28-byte request; RDX optional existing aux',
 'normalize request; allocate/reuse32-byte aux; transient only backing+10 bit4clear AND tag2metadata+11!=FF; materialize now iff tag2metadata+10==1; reuse updates ALL matching recipes in selected backing slot',
 'before old aux release or request append',
 'native exact normalized view publication, or pending-request ticket retained',
 'writer before selected80-byte slot lock; no owner callback into blocked source domain',
 'create_or_replace_aux(backing publication, request, expected prior aux generation)',
 '01BCA490 full FDE;01BCA95C;01BCAB21;01BCAB30',
 'request stores28 bytes at node+18..33; node+34/+3C buffer suffix separate; immediate failure destroys even passed existing aux; descriptor creation does not populate texels'),
('aux-materialize','0852FE10','actual transient slot, pending request node and backing',
 'first physical planning; then F08 slot lock; visit request nodes and materialize current sampled/buffer view; leave request list resident',
 'before raw request/aux/backing use; same request identity as create/cancel',
 'per-aux native publication after physical content/readiness dependency join',
 'outer domain inherited before slot lock; slot callback cannot reacquire blocking world',
 'fulfill_aux_request(exact request generation, exact backing generation)->ViewPublication',
 '08530137..085307xx;0852FE10 full FDE',
 'F08 iteration is not unlink/ack; transient mode=1 does not prove all images have initialized contents'),
('aux-cancel','0852E140','RDI aux; tag2 metadata identifies exact slot',
 'save next; remove ALL matching64-byte request nodes; recycle nodes/count under slot lock; unlock;01BCBAB0;free32-byte aux',
 'before first pending list access; prohibit later fulfillment for consumed request generation',
 'unlink complete then aux CPU free; native recordings retain leases',
 'world/source admission before slot lock; preserve internal recursive slot-lock protocol',
 'cancel_aux_request_and_unpublish(exact request,aux,backing generations)',
 '0852E140;0852E237;0852E252',
 'no single-node erase; pending and already-materialized requests may coexist'),
('row-resource-delete','02C286B0','RDI P; nondeleting resource teardown',
 'tag lanes then constant/suffix ranges then CPU block then aux list; clear P+30/P+28 and u16+3A; leaves row shell for caller',
 'before tag decrement; expected row publication must match',
 'aux header disposal; caller separately frees P',
 'inherit source writer; tag lock released before backingdrop',
 'retire_row_resources(exact row publication)->CPUFootprintReceipt+UnpublishedNativeResources',
 '02C286B0 full FDE;07D13BA9 caller',
 'do not free P+10 separately; do not invent P+8/+10 zero stores'),
('instance-delete','00C88D30','RDI I; actual constructor/publication mode',
 'delete all P in order with same resources; owning-only dictionary decrement and null-terminated backing list; remap rows;I+10 backing;I',
 'before vptr write/first child access; detached ownership from actual invoke not enqueue',
 'instance allocator shell return and outer callable actual counted retirement',
 'inherit parent writer before every resource/bank lock',
 'retire_instance(exact publication, exclusive/detached ticket)->CPUReceipt+native retire requests',
 '00C89418 mode gate;00C89433 dictionary;00C89548 list;02F10310 remaps',
 'bit2 controls dictionary AND list only; no universal A295B20 borrowed classification'),
('tag-reservation-create','00C81BD0','RDI untagged8-byte object; SI ref increment (20hex row)',
 'lock stripe; existing id adds refs; absent id pop E381C30, publish tag+6,allocate backing+embedded aux/descriptor,table entry then ref increment',
 'before tag+6/table mutation; capture same table/backing generation coherently',
 'table pointer plus counts after all construction; actual texture data later',
 'source admission before E376350 stripe; release outside observer callback',
 'retain_texture_reservation(tag identity, actual existing texture owner)->ReservationLease',
 '00C81BD0;00C7B100;00C79350/00C82A60 refresh',
 'table id/refcount/descriptor allocation != initialized texels or native sampled readiness'),
('tag-stream-refresh','00C82A60','actual streaming reservation/materialization record',
 'stream selection/materialization/retire changes the reservation backing and readiness lanes independently of instance lifetime',
 'before refresh table/backing mutation, not lazy at material capture',
 'existing upload/content owner completes exact selected mip/content span',
 'stream provider lock/callback order must join parent source domain without GPU waits',
 'refresh_texture_publication(existing owner, range/mips, decoded/upload content receipt)',
 '00C79350 calls00C82A60;original full FDEs;existing native texfamily/upload services',
 'NOT a new catalogue; full mixed stream recipe not installable from this contract alone'),
('tag-reservation-retire','00C7B100','RDI untagged object; RSI exact16-byte table entry',
 'final ref only; release whole64K rounded buddy span OR suballocation/slab; recycle entry;cleartag+6;live--;return backing',
 'caller holds stripe before20hex decrement; join both entry+8 and+A zero',
 'caller unlock then00C87990 backingdrop then clear exact pass lane',
 'stripe under writer; backing/resource teardown OUTSIDE stripe',
 'retire_texture_reservation(exact tag/table/backing generation, actual span disposition)',
 '00C89747;00C89822 ABI;002EED70;002ED3C0;00C89781',
 'whole branch skipsE55D3A0; suballoc accounting uses negative outdelta iff requested&F000 else requested size; no double AMPR unmap; not sampler'),
('aux-token-retire','01BCBAB0','RDI aux; exact+18 token and owning slab',
 'range classify texture alias/buffer aggregate; zero token bytes; push exact slab index;live--;unlock;clearaux+18',
 'before native unpublish or stock freelist mutation',
 'CPU token cleared; old native view stays leased',
 'writer before slab lock; no new world acquisition in callback',
 'unpublish_aux_generation(existing view owner, exact publication, stock disposition)',
 '01BCBAB0;startup_prim_texfamily.rs release_guard',
 'release_guard may return false intentionally to stock-push; not a native-only retirement receipt'),
('backing-drop','00C87990','RDI backing; old u16+46 count',
 'only old1 finalizes; transient tag2 unlink/physical slot; ordinary native/storage disposal then002F2630 metadata/aux registration retire',
 'after stripe unlock; exact backing publication before decrement',
 'CPU backing destruction separate from native final lease/completion',
 'inherit source scope; preserve backing/transient callbacks without lock inversion',
 'drop_backing_reference(existing owner generation, storage disposition, all current views)',
 '00C879B1;03E934C0;03E93650;002F2630',
 'no stock renderer command-segment/context bookkeeping natively; no native GPU completion as CPU ack'),
('owned-dictionary-drop','00C90030','RDI dictionary; I+8 last dword ref',
 'parent+10 refdrop/recurse;clearparent;ordered backing list+30/count38;free owned capacity arrays;PagedResourceBase;003A2900',
 'before parent decrement or texture drop, inherit owning I transaction',
 'page-group disposal then caller003A3D90 shell return',
 'source/mount admission before dictionary and backing owners',
 'retire_dictionary_generation(existing mount owner, owned backings, exact page-group disposition)',
 '00C8942A..43B;00C90030;003A2900',
 'borrowed clone skips this refdrop, but must retain native views it uses independently'),
('owned-remap-drop','02F10310','I+20, u16 capacity I+2A;24-byte rows',
 'free row+8 iff u16row+12 capacity nonzero;free row storage;clone copied2*count bytes via084E41D0',
 'before array copy/replacement/destruction',
 'last exact u16 remap read; allocator return follows',
 'inherited source transaction; immutable native remap snapshot',
 'retire_instance_remap(owned row bytes, publication identity)',
 '00C7CD8A;084E41D0;02F10310;00C8945E',
 'remap rows not texture/aux resource refs; capacities differ from initialized count'),
]
SOURCES = '''00C7CAE0 00C7D030 00C7CDE0 00C819C0 03949320 03948E30 00C78390 00C7C950
00C7EF10 00C7E6E0 00C7F100 00C800B0 00C802A0 00C7DE90 0854A2A0 0854A410 0854A0C0
07D13480 0032AF00 07D118E0 00C7C470 00C78250 00C8A070 06375450 0637B150
00AA7C90 0854A590 01404490 01404590 01BCA490 01BCABF0 01BCADB0 0852FE10 0852E140
01BCBAB0 02C286B0 00C88D30 00C81BD0 00C7B100 00C79350 00C82A60 00C87990 002F2630
003A2900 00C90030 02F10310 084E41D0 084E4630 002ED3C0 002EED70 03E934C0 03E93650
08545C10 08549C10 06F56E80 002EBB00 019889D0 02C28560 02C28670 02C284B0
089F5920 089F6660 089F6260 03507B50 0699D430 057147D0 03C53C50 003A4CA0'''.split()
TARGETS = '''00C7CAE0 00C7D030 00C819C0 03949320 00C78390 00C7C950 00C7EF10 00C7E6E0
00C7DE90 01404490 0854A590 0854A2A0 0854A410 0854A0C0 0852E140 02C286B0 00C7B100'''.split()
SITES = '''07D13972 07D13ADE 07D13B5C 07D13BA9 07D13BB6 07D13BD0 00C7CC8C 00C7CC57
00C7CD8A 00C7DA61 00C81ACF 00C81BBB 0140455B 0854B067 0854B0B4 0854B7A8
0854BB06 0854BB3E 0854BB78 0854BB9A 0854BBA9 0854BBAF 0854A224 0854A263 0854A267 0854A27B
002EBD7F 002EBEA2
02C28593 02C285A0 02C27C8B 02C27D2B 02C284CE 089F5B7C 089F5C36 089F5CE9 089F673D
03508477 0699E79E 0854A9E7 0854B1CF 0854B7BC 08549EC5 00C7B1F8 00C7B27C 00C7B285 00C7B28B
0854AE97 0854B75D 0854BB01 06F56E9B 06F56EBA 0854A2B7 0854A2F2 0854A37A
00C89418 00C8942A 00C89433 00C89548 00C89747 00C89822 00C89781 0852E237 0852E252'''.split()
NAMES = {
 '00C7CAE0':'CopyShaderGroupInstanceBorrowingDictionaryAndList',
 '00C7D030':'FindOrCreateOwnedShaderGroupVariant',
 '02C28560':'DestroyShaderGroupInstanceResourcesKeepingShell',
 '00C819C0':'CopyShaderParameterRowAndRetainTaggedTextures',
 '00C7DE90':'BuildShaderRowConstantRangesAndTextureSemanticSuffix',
 '00C78390':'CopyMatchedShaderRowMember',
 '00C7C950':'WriteShaderRowConstantMemberWithStampedRangeReplacement',
 '0854A2A0':'RetirePrebuiltConstantRangeByLastEpoch',
 '0854A410':'AllocatePrebuiltConstantRange16ByteUnits',
 '01404490':'SelectOrAppendDerivedShaderTextureView',
 '07D13BD0':'PublishReplacementChildShaderRow',
 '08549C10':'LookupPlacedShaderTextureOrStreamingTag',
 '06F56EBA':'InstallPlacedShaderTextureLookupCallback',
 '0852E140':'CancelAllPendingAuxRequestsThenReleaseAndFreeView',
}
RUNTIME_FILES = [
 'crates/sv-prim/src/startup_prim_texfamily.rs',
 'crates/sv-prim/src/startup_txd_views.rs',
 'crates/sv-prim/src/startup_prim_rawview.rs',
 'crates/sv-prim/src/startup_prim_textureview.rs',
 'crates/sv-prim/src/startup_lifetime.rs',
 'crates/skylinevice-arena-host/src/prim/native_geometry/world_material.rs',
]

def sha(data):
    return hashlib.sha256(data).hexdigest()

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--source-root', type=Path, default=Path('D:/SkylineVice'))
    ap.add_argument('--check', action='store_true', help='compare deterministic outputs without writing')
    args = ap.parse_args()
    out = Path(__file__).resolve().parent
    repo = out.parents[2]
    spec = importlib.util.spec_from_file_location('instance_elf', repo/'tools/census/r52_u4/elf.py')
    assert spec is not None and spec.loader is not None
    elf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    assert sha(elf.m) == SHA, 'Wrong original ELF'
    assert Path(elf.ELF).resolve() == (args.source_root/'_decomp/ps5-retail/eboot.elf').resolve()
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
        i = bisect.bisect_right(starts, site)-1
        assert i >= 0 and site < fdes[starts[i]], f'No FDE at {site:08X}'
        start = starts[i]
        if start not in cache:
            cache[start] = list(elf.cs.disasm(elf.read(start,fdes[start]-start),start))
        return start, fdes[start], cache[start]
    result: dict[str, Any] = dict(kind='static-instance-resource-publication-contract',baseline=BASE,runtime_reference=RUNTIME,
        elf_sha256=SHA,runtime_observed=False,canonical_names_applied=False,
        native_instance_publication_receipt_implemented=False,production_cpu_lifetime_issuer=False,
        universal_source_exclusion_proved=False,boot_authorized=False,
        scope='Named admitted producers and exact semantic resource-owner boundaries, not all game texture streaming algorithms',
        gate='Engineering prerequisite: implement/join required existing-owner publication and retire receipts; parent scheduling gate remains independent',
        canonical_hash_scope='Git blob bytes for runtime source; LF-normalized collector; raw ELF/pseudo-C separately',
        collector_sha256=sha(Path(__file__).read_bytes().replace(b'\r\n',b'\n')),
        original_functions=[],operation_spans=[],source_files=[],missing_pseudoc=[],direct_edges={},relocations=[],runtime_files=[])
    for text in dict.fromkeys(SOURCES):
        a = int(text,16)
        s,e,ins = containing(a)
        assert a == s, f'Source request {text} is interior to {s:08X}'
        p=args.source_root/f'target/pseudoc/{text[:2]}/{text}.c'
        if p.exists():
            b=p.read_bytes()
            result['source_files'].append(dict(path=p.relative_to(args.source_root).as_posix(),sha256=sha(b),lines=len(b.splitlines())))
        else:
            result['missing_pseudoc'].append(p.relative_to(args.source_root).as_posix())
    for text in dict.fromkeys(SITES+[r[1] for r in CONTRACTS]):
        a=int(text,16);s,e,ins=containing(a)
        j=next((i for i,x in enumerate(ins) if x.address==a),None)
        # Never silently bless an interior byte as an operation/installer site.
        if j is None:
            k=max(i for i,x in enumerate(ins) if x.address<=a)
            result['operation_spans'].append(dict(requested=text,valid_instruction_start=False,
                containing_instruction=elf.fmt(ins[k]),function_start=f'{s:08X}'))
            continue
        part=ins[max(0,j-3):j+7];lo=part[0].address;hi=part[-1].address+part[-1].size
        win=[];n=0
        for x in ins[j:]:
            win.append(x);n+=x.size
            if n>=5:break
        result['operation_spans'].append(dict(requested=text,valid_instruction_start=True,
            is_fde_entry=a==s,function_start=f'{s:08X}',start=f'{lo:08X}',end=f'{hi:08X}',
            bytes=elf.read(lo,hi-lo).hex(),instructions=[elf.fmt(x) for x in part],
            fingerprint_5plus_bytes=elf.read(a,n).hex(),fingerprint_length=n,
            authorization='None: original operation/version fingerprint only, not installer overlap/replay proof'))
    # One executable-segment scan for all requested direct CALL/tail-JMP targets.
    wanted={int(x,16) for x in TARGETS}
    edges: dict[str, list[dict[str, Any]]] = {x:[] for x in TARGETS}
    candidates=[]
    for s,e,off in elf.code_segments():
        buf=elf.m[off:off+e-s]
        for opcode in (b'\xe8',b'\xe9'):
            j=buf.find(opcode)
            while j!=-1:
                if j+5<=len(buf):
                    target=s+j+5+struct.unpack_from('<i',buf,j+1)[0]
                    if target in wanted:candidates.append((s+j,target,opcode==b'\xe8'))
                j=buf.find(opcode,j+1)
    for site,target,call in sorted(candidates):
        try:s,e,ins=containing(site)
        except AssertionError:continue
        x=next((x for x in ins if x.address==site),None)
        if x and x.size==5 and x.mnemonic==('call' if call else 'jmp'):
            edges[f'{target:08X}'].append(dict(site=f'{site:08X}',caller=f'{s:08X}',kind='call' if call else 'tail',bytes=bytes(x.bytes).hex()))
    result['direct_edges']=edges
    # Scan rel32-bearing RIP operands, then retain only original-FDE instruction
    # boundaries. A decode beginning at06F56EBB invents a second32-bit writer.
    import numpy as np
    rip_candidates=set()
    for s,e,off in elf.code_segments():
        buf=elf.m[off:off+e-s]
        for align in range(4):
            count=(len(buf)-align)//4
            words=np.frombuffer(buf,dtype='<i4',count=count,offset=align)
            positions=np.arange(count,dtype=np.int64)*4+align
            for tail in (0,1,4):
                targets=words.astype(np.int64)+positions+s+4+tail
                for destination in (0x0AB20B60,0x0A295B20):
                    for pos in positions[targets==destination]:
                        for back in range(1,9):
                            site=s+int(pos)-back
                            part=elf.dis(site,16)
                            if not part:continue
                            x=part[0]
                            if x.size==back+4+tail and any(op.type==elf.X86_OP_MEM
                                and op.mem.base==elf.X86_REG_RIP
                                and x.address+x.size+op.mem.disp==destination for op in x.operands):
                                rip_candidates.add((site,destination))
    result['callback_cell_refs']=[]
    result['instance_vptr_refs']=[]
    for site,destination in sorted(rip_candidates):
        s,e,ins=containing(site)
        x=next((x for x in ins if x.address==site),None)
        if x:
            key='callback_cell_refs' if destination==0x0AB20B60 else 'instance_vptr_refs'
            result[key].append(dict(site=f'{site:08X}',function=f'{s:08X}',
                bytes=bytes(x.bytes).hex(),instruction=elf.fmt(x)))
    assert [r['site'] for r in result['callback_cell_refs']]==['06F56EBA','0854AE97','0854B75D']
    assert [r['site'] for r in result['instance_vptr_refs']]==['00AA7DCD','00C7CAF1','00C7D75B','00C88D52','02C2856A']
    # The callback cell has a real initial relocation and a concrete startup override.
    assert elf.q(0x0AB20B60)==0x08545C10
    assert elf.q(0x0A295B28)==0x00C88D30
    assert elf.q(0x0A295B20)==0x02C28560
    for a in (0x0AB20B60,0x0A295B20,0x0A295B28):
        result['relocations'].append(dict(cell=f'{a:08X}',target=f'{elf.q(a):08X}',raw=elf.read(a,8).hex(),relative_addend=elf.REL.get(a)))
    result['data_spans']=[]
    for a,n,label in [(0x09AB0C60,16,'derived sampled view request seed'),
                       (0x09E8DE40,120,'15 qword numeric member type sizes')]:
        b=elf.read(a,n)
        result['data_spans'].append(dict(start=f'{a:08X}',bytes=b.hex(),sha256=sha(b),label=label))
    result['review']=dict(route='independent Reviewer-Claude original ELF review; corrections joined by parent',
        corrections=['tag2 metadata vs request-node offsets and backing gate','slot0 nondeleting instance teardown',
        'retire clone-owned copied row, not source row','standalone task/dedicated/global row owners',
        'placed matched vs mismatched layout','copy-before-native-retire old contents',
        'whole/suballoc accounting branches','out-tag written before readiness/fallback',
        'existing aux destroyed on materialization failure','zero-sized range alias and P+20 initialized footprint'],
        limit='Reviewer checked original pre-correction draft; parent verified and integrated corrections; no second full independent pass')
    for a,ins in sorted(cache.items()):
        e=fdes[a];b=elf.read(a,e-a);end=ins[-1].address+ins[-1].size if ins else a
        result['original_functions'].append(dict(start=f'{a:08X}',end=f'{e:08X}',sha256=sha(b),bytes=b.hex(),
            linear_decode_complete=end==e,instructions=[elf.fmt(x) for x in ins],
            limit='FDE-aligned linear decode is static footprint, not executed CFG or fully recovered algorithm'))
    result['callback'] = dict(cell='0AB20B60',initial='08545C10',startup_writer='06F56EBA',writer_function='06F56E80',
        selected_override='08549C10',consumers=['0854AE97','0854B75D'],
        limit='original-cell RIP scan found one writer after FDE-boundary filtering; no runtime callback selection observed')
    # Verify the exact writer and its LEA source from the original FDE.
    ins=containing(0x06F56EBA)[2]
    lea=next(i for i in ins if i.address==0x06F56E9B)
    assert lea.address+lea.size+lea.operands[1].mem.disp==0x08549C10
    writer=next(i for i in ins if i.address==0x06F56EBA)
    assert writer.mnemonic=='mov' and writer.operands[0].size==8
    assert writer.address+writer.size+writer.operands[0].mem.disp==0x0AB20B60
    for path in RUNTIME_FILES:
        blob=subprocess.check_output(['git','show',f'{RUNTIME}:{path}'],cwd=repo)
        result['runtime_files'].append(dict(revision=RUNTIME,path=path,git_blob_sha256=sha(blob),
            notable_lines=[dict(line=i+1,text=line) for i,line in enumerate(blob.decode().splitlines())
                if any(k in line for k in ['pub fn release_guard','pub fn acquire_published(', 'pub fn retire(',
                    'pub fn retire_backing(', 'pub fn acquire(', 'pub fn retire_object(', 'prebuilt epoch cell'])]))
    result['counts']={k:len(result[k]) for k in ['original_functions','operation_spans','source_files','missing_pseudoc','relocations','runtime_files']}
    result['counts']['contracts']=len(CONTRACTS)
    result['counts']['direct_calls']=sum(sum(e['kind']=='call' for e in rows) for rows in edges.values())
    result['counts']['tail_jumps']=sum(sum(e['kind']=='tail' for e in rows) for rows in edges.values())
    def table(header, rows):
        import io
        f=io.StringIO(newline='');w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(header);w.writerows(rows)
        return f.getvalue()
    names=[]
    for a,name in NAMES.items():
        names.append([a,name,'function' if a in SOURCES else 'instruction',
            'Proposed alias only; retain meaningful canonical name. Original ELF '+SHA+'; instance-publication contract '+BASE])
    outputs={'evidence.json':json.dumps(result,indent=2)+'\n',
        'contracts.tsv':table(FIELDS,CONTRACTS),'names.tsv':table(['va','name','kind','comment'],names)}
    for filename,text in outputs.items():
        p=out/filename
        if args.check:
            assert p.read_text(encoding='utf-8')==text, f'Drift: {filename}'
        else:p.write_text(text,encoding='utf-8',newline='\n')
    print(json.dumps(dict(mode='compared' if args.check else 'generated',**result['counts']),indent=2))

if __name__=='__main__':
    main()
