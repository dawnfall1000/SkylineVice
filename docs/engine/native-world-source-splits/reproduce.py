"""Static source/resource-split evidence. Never installs or executes title code.

Run: py -3.12 docs/engine/native-world-source-splits/reproduce.py
Canonical text hash scope is LF-normalized Git blob bytes; ELF bytes stay raw.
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
from typing import Any

BASE = '0eacbddec779c5933e3b7c9185d2f4f566b892d7'
RUNTIME = '7cefa1657cbbf8b6a68f2fcf2e2ea1d07c480542'
SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
FIELDS = 'owner site receiver operation publication last_cpu_use writer_exclusion native_interface evidence proof_limit'.split()
# Authoritative operation rows, not a census of every instruction or all modes.
CONTRACTS = [
('proxy-handle','032E6050','RDI proxy; ESI u32 full handle','retain new byte ref; exchange+E4; drop old; reset/recycle on zero','before new retain, not only032E6090','reset and old full-handle ring publication','shared writer admission; nested inherit','replace_source_field(ProxyE4,new_handle)','032E6050; README section1','preserve original return registers; not bool; all six callers'),
('child-handle','00D58750','child plus original asset list','select nonzero asset+78; retain; exchange child+50; release old','before00D588F3 retain','old reset/ring and caller continuation','same domain as admitted child collector','replace_selected_child_source','00D588F3 00D588FA 00D5893A; A2603C8','same source record family as proxy, not disjoint'),
('source-reset','011BD2B0','RDI R=E63EF60+B8+B0*lo16','exact CPU reset and ordered four range refdrops','before preceding decrement at each ingress','four ranges invalidated; ring payload before sequence','inherit writer; reset-only hook too late','reset_last_source(R)','011BD2CE..011BD6DE; README section1','leave R+4C..57 and AC..AF untouched'),
('asset-detach','01CAC1F0','owner and 56-byte asset row; arg3 policy','state changes; source drop; independent range invalidate; SMH detach','before asset state/refdrop','row+30/34 invalidated; SMH release and notify','same domain; streaming drain must not block child admission','detach_asset_source_row','01CAC49C 01CAC657 01CAC74E; README section1','011BB690/0423A150/08B9CE30 independent shared referents'),
('source-refresh','08B48560','shared source R and selected lane','allocate/fill mode7 ranges; failure or inactive invalidate','before AB flag / IDs / raw destination publication','actual CPU range fill and publication','same domain including06221210/08B7F8F0','refresh_source_ranges','08B48B09 08B48C9A 08B491DE; README section2','IDs precede payload; no readiness inferred from count'),
('source-range-reclaim','08740000','mode7 range table and pressure state','pending reclaim; live metadata repack','before pending table scan','last CPU access to old interval','source admission and native range reuse owner','retire_or_move_range','0874008A 087400A5 08740111','shared primitive; mode7 RDI=E63EF60 only; pressure-gated, not payload copy'),
('composite-callable-drop','011ABD60','outer+ A98/A30 drop and aligned payloads','vptr;150refdrop; AA0 lock/clear; two callable drops; arrays; base tail','before first destruction mutation','caller wrapper final pool return','inherit outer domain, before E639F70','drop_outer_callable','011AC2E1 011AC2EF; producer06374D10','mapped drops000012D0 RET; not queued invoke acknowledgement'),
('control-strong-weak','011AC500','RDI nested header','strong--; only if zero call+10 then weak--; weakzero call+18','before first strong decrement','nested arrays and control weak free','inherit source domain; native workspace slices independently leased','drop_workspace_control','011AC57C 011AC62A 011AC635 011AC646','CPU workspace bitmap return not safe native byte overwrite'),
('source-reference','0637B0F0','outer+150 reference; selected+158 alias','exchange source null; decrement; lastref source-state teardown','before exchange','caller outer free/return; finalS later','same domain includes011BBFD0/shutdown inlines','drop_source_reference','0637B105 0637B111; README section3','does not clear selected alias or immediately free S'),
('source-cohort-retire','00C95340','RDI S','retire five materials; clear arrays/keys; queue shells; unregister owners; release packed deps','before detach; normal00C95C40 synchronous call','materials, counts/keys, effect queue, owner callbacks, packed dependency drops complete','inherited source writer; B10ED40/B10EB90 below domain','retire_source_cohort','00C95F80 00C95525 00C955A7; README section7','not type8; type6 optional dispatch also serves it'),
('source-final-retire','00C87C80','shared dispatcher; exact tag8 record carries S pointer','drop pending callable; arrays/wrappers cleanup; B9C2720 return','before dispatcher arm first mutation; tag4 source drops earlier than tag8','record pointer/tag cleared after pool return','outer drain admission before B10C980','retire_source_record','00C87D5D 00C88275 00C88A42','direct reader of same S+270 storage; not disjoint'),
('child-derived-delete','003AA240','actual constructor-matched child','derived arrays/resources first; shared handle then detach map','before derived first write/callback','child slab return AND detached actual CPU acknowledgement','outer scope inherited through all deleting slots','delete_child_generation','003A9970 003AA5D0 003AA26B 003AA3A1','body return does not retire detached map'),
('selector9-release','003A99A0','child stream cells+1A0/+1A4; packed+150','two original stream-release passes, strings and arrays','before first XADD/packed decrement','drain callbacks and CPU cleanup complete','no blocking new domain acquisition inside stream drain','release_child_stream_dependencies','003A99E9 003A9A13 003A9A65 003A9A8F','011B89F0 may recurse/wait; cannot blanket-lock it'),
('detached-map','07D118E0','RDI payload with one map qword','delete occupied clone values; reset storage; free header','before map field load','last CPU header/free then wrapper counted retirement','child ticket follows actual invoke; RET drop is not ack','delete_detached_map','07D119B1 07D11957 07D1196B 07D1198E','also inlined in0310D940 before rebuild'),
('clone-instance','00C88D30','RDI 38-byte A295B20 clone','tag refs; ranges; CPU block; aux; row; owned tail frees','before any child decrement/free','CPU shell free; native resources retain last-use leases','inherited exclusive detached ownership; resource locks nested','delete_detached_clone','00C88D59 00C8938B 00C8945E; README section5','clone borrowed dictionary/list proven by00C7CC8C; other classes need own recipe'),
('tagged-texture','00C7B100','RDI tag object; RSI table entry','detach reservation; clear table; recycle tag; return backing','before tag ref decrement','unlock then backing drop then clear pass lane','tag lock inside writer; backing drop outside tag lock','drop_tagged_texture','00C89747 00C89822 00C89781','not Vulkan sampler delete; native AMPR PLT alone not owner receipt'),
('clone-range','00C7DE90','pass row generation; constant ordinal or semantic suffix','publish prebuilt byte ranges; epoch-directed retire','before allocation/publication/retire','last CPU read; native recording/completion leases separately','same writer publication domain','retire_prebuilt_range','00C88DF0 00C88F07 00C88ED2','suffix is semantic table natively, not descriptor-index bytes'),
('clone-aux','0852E140','aux identity and backing/request identity','unlink every pending node or unpublish ordinary view; free aux','before unlink/native unpublish','CPU aux free; deferred native leases retained','writer before slot lock; no nested domain acquire','retire_aux_generation','00C89082 00C890B5 0852E237','release_guard may intentionally stock-push token; not native-only retire API'),
('type3-retire','002A5920','C032188 slots; extension+1C','rotate3bank; scrub IDs; return256byte slots','before source read/refresh/retire','selected interval capture; native backing completion separate','domain before list lock','retire_typed_slot(Type3,id)','065426E2 0654294B 065425C0','raw delete ID differs from refresh>>4; invariant unresolved, do not normalize'),
('type6-rotate','002A5880','BF8F578; W/I and two cursors','rotate2 scratch bases; zero cursors','before buffer overwrite eligibility','last CPU copy; native upload lease retained','domain before scratch/source lock','rotate_typed_scratch','014435C0 002A5880 002A591B','strict< capacity; failed reserve still advances; init formula differs'),
('type10-retire','002A5360','BF71B98 slots; 1F8-byte source rows','retire old index/3; publish3*new; pack3x100bytes','before refresh ID/payload stores','CPU row copy and last native consumed range','domain before retire list lock','retire_typed_slot(Type10,id)','065358F0 06535300 027329A0','300byte pool not504byte CPU source array'),
('type18-retire','00A6B540','C02EF88 1280bytes; C02F008 192bytes','separate3bank slot return and pending reserve-prefix return','before each shared source read/reclaim','four copied frame packets then actual native completion','domain before C02EFD0/list locks; release first lock before second','retire_type18_slots_and_reserves','063720CB 063720DA 00A6B5A8 00A6B629','reserve list has no bank flip or ID scrub; two pools not S'),
('instance48-retire','002A5430','BF8F640 over E639E18; typed IDs','snapshot counts; flip2bank; typed then instance return; callbacks','before source row/typed range reclaim','source CPU captures; native range use separately','both postdrain and scheduled0626DBD0 admitted','retire_instance_and_typed_rows','003538B7 00353EA6 002A554F 002A561C','48byte draw row is not deferred-child node; reachable shared dependency'),
('source-bit0','05C6A210','RDI S; RSI entity; RDX definition','CPU rows/asset catalogue selection;512byte slot publication','before parent05C71CCC','parent metadata consumption and final source use','inherit parent; protect global catalogue/slot copy','publish_source_cpu_rows_and_slot','05C71D96 05C6F06D 05C6F08F','historical ps5-startup-slot-buffer.md input+200 claim corrected:512byte stack recipe'),
('source-bit1-child','05C707C0','S/entity/definition actual triple','three effect shells;five material resources;borrowed texture arrays','parent scope before deferred choice','actual child invoke/drop and counted retirement','ticket inheritance not thread-affine mutex transfer','publish_source_resource_cohort','05C70D37 05C712C2 05C7132A 05C714C4','no implicit rollback: nulls appended/stored; drop-before-invoke owns nothing'),
('source-common-tail','05C71CA0','S/entity/definition; embedded/queue flags','dependency retention; dense row joins; SMH tail notifications','before first write05C71CCC','all parent writes plus actual child retirement','one source domain; inherited children and shared-node mutation','finish_source_write','05C72506 05C72A63 05C737BD','05C72506 still mixed; no CPU continuation stamp'),
('source-SMH','05C63A80','S/entity/definition; selected SMH owner','latch; source/SMH row rebuild; indexed handles; notify','before05C63AB4 latch','last SMH/source publication plus parent tail','same domain incl01CAC1F0/0423A150 source ingress','rebuild_source_instances','05C67CFD 05C67DE3 05C67E30 05C6821B','store-before-retain arm distinct from032E6050; full numerical translation not supplied'),
('proxy-release-ingresses','011BCBE0','self+E4; base/direct or inherited release','exchange+E4;byte refdrop;lastreset;fullhandle recycle','before entry first write/refdrop; parent full releases earlier','base tail CPU/resource completion','011BC160/7B0/033CAC80/03962800 outer scopes before bank lock','release_proxy_source','011BC169 011BC7C1 011BCC53 033CAC87 03962807','shared reset census all16 direct sites retained; not reset-only'),
('source-tagged-retire','00C87C80','RDI16byte tag record; tag4 vs tag8 distinct','tag4 undoSMH/source arrays;tag8 finalS; other tags own recipes','outer dispatcher/drain before tag4 first exchange','each exact tag CPU teardown/ack','source admission outside queue locks; never tag8-only entry override','retire_tagged_source_cohort','00C8843A 00C885B4 00C885C5','shared entry fingerprint dispatches every tag, not hardcoded8'),
('source-frame-snapshot','0625AA20','no new semantic arg; all500 source rows','reclaim/remap;clearR+50;reserve;publishpointer;copy80bytes','before reclaim/map or firstR+50clear','last raw source read and frame publication','same source domain; stream drain/waits separately proved','publish_source_frame_snapshot','0625AA82 0625ABEF','snapshot ptr not allocation lease; copies0..4F not reset footprint'),
('registry-map-writers','00CCDFC0','registry record and full extension factories','publish record then initialize; clears/splices before destruction','before00CCE9C9 publication or firstunlink','complete factory/assign/clear work','same source domain; inherit nested writer','publish_or_retire_registry','ecda5f54:resource-contract README5','already solved sibling source; do not duplicate catalogue/owner'),
('parameter-map-writers','03828380','D6FF2D8/default/semantic','whole default+semantic+insert/rehash and shutdown','before any source/publication/decrement','whole CPU map operation','world then short misc acquire; no owner callback/wait','capture_structured_read','ecda5f54:resource-contract README3/5;064D9FF0/0699D430','existing owner service dfef2785 independently pinned, not merged here'),
('image-map-writers','064D9620','CC65B38/default/semantic; sibling separate','materialize;insert/rehash;publishroot;stage1retire','before occupancy/defaultdrop/semantic writes','complete caller store after nested insertion','world then short texfamily acquire;no owner->world','capture_sampled_read','ecda5f54:resource-contract README4/5;04090E10/064D9830/064E8860','key0/nullhit/default/disabled remain distinct; no secondmap alias'),
('resource-map-bootstrap','06486730','both maps/defaults/semantics','clear CPU headers/defaults/semantics','before admitted reads or under writer','all CPU reset publications','inherit world domain; no GPUwait','reset_resource_map_publications','ecda5f54:resource-contract README5','scalarCC65B28=20.0f; bootstrap does not clear allocatedgroups'),
]
SOURCES = '''00CCDFC0 03828380 064D9620 06486730
011BC160 011BC7B0 011BCBE0 033CAC80 03962800 0625AA20 06AAD150
07D14F80 07D19E50 07D1AFC0 07D16730 00C7D030
032E6050 006A75B0 05075550 058EA8A0 058EF040 05965720 06047E50
00D58750 00D598C0 011BB690 01CAC1F0 0423A150 08B9CE30 066F9400 08051110
011BD2B0 025CED50 025DC340 08B48560 0899F500 06221210 08B7F8F0 01353AE0 026044D0 08740000 08739BE0
011ABD60 011AC310 011AC500 06374D10 06375450 0047CBA0 05C437A0 05C449E0
01493920 063763D0 063563D0 063D7E50 063E37D0 063E3800 033054C0 063E3830 003A4C50
011BBFD0 0637B0F0 05C73B10 00C87C80 05C745A0 05C74A00 06037CB0 05C73BB0
003A9F90 003AA0D0 003AA0A0 003AA3F0 003AA4A0 003A9E90 003A9CE0 003AA5A0 003AA5D0 003A9970 003A99A0 003AA240
063E0F90 063E10B0 063E11A0 063E12A0 063E13A0 063E14E0 063E15F0 063E16F0 063E1870 063E1C40
011B89F0 003B1C20 07D118E0 07D13480 0032AF00 0310D940 03D35790 008DE790 0047CB90 08ABE6B0
00C7CAE0 00C88D30 00C819C0 00C81BD0 00C78390 00C7DE90 00C7B100 00C87990 002ED3C0 002EED70
083FA0A0 083FA640 083FA550 083FA720 083FA540 08480C50 002ED3A0
03E934C0 03E93650 002F2490 002F2630 0852E140 01BCBAB0 00C90030 02F10310
002A5430 002A5920 002A5880 002A5360 00A6B540 00351970 0653C490 014A8070
0653C840 03DF1290 037C9230 065426C0 065425C0 06542640 00925250
00D544B0 03DF1360 03DF1270 0653BD90 014435C0 009252F0 0652BE80 01EF43F0
034AC3A0 03DF0FF0 037C9480 065358F0 06535300 06535830 027329A0 00925280
02F8A9F0 038D7570 037C9790 0653C3A0 00925400 023F9F60 038D7790 038D7AF0 03722C70 0460B6E0
0117F2F0 003E85D0 00924760 011BCBE0
05C71CA0 05C707C0 05C71940 038631E0 041C9100 014C4B50 014C4670 014C9990
05C63A80 05C6A210 05C5B6D0 05C6F540 005D0E20 08B043A0 02074300 02075B90 020742E0
063562A0 05C70690 0243A080 041DA770 08B04270 02D42870 05C5B660
00C95340 00C95C40 00C95770 05C80460 020737C0 001470D0 014C2EE0 014C3220 00149DD0
0330C590 002F0BE0 00C8B9E0 05B9B410'''.split()
SITES = '''011BC169 011BC7C1 011BCC53 033CAC87 03962807 0625AA82 0625ABEF
00C8843A 00C885B4 00C885C5 00C955B1 00C95624 00C95626 00C956A2
00C88ED2 0423A86C 0423B7BF 003A9FC6 032E6090 00D588F3 00D588FA 00D5893A 011BB77A 01CAC49C 01CAC657 01CAC74E
0423A5FF 0423A6E5 0423A985 0423AA9B 0423B482 0423B513 0423B53D 0423BCB8 08B9E99B 08B9EA6D
011BD2CE 011BD3E2 011BD3F5 011BD6DE 08B48B09 08B48C9A 08B491DE 0874008A 087400A5 08740111
011AC2E1 011AC2EF 011AC360 011AC368 011AC375 011AC57C 011AC62A 011AC635 011AC646
06375236 0637526A 06375348 06375369 011ABD8E 011BBFF0 0637B105 0637B111 003EC3C4 003EC3D4
05C7477A 05C7477E 00C87D5D 00C87E7E 00C87EA8 00C88275 00C88A42
003A9FAD 003A9FBA 003AA157 003AA268 003AA26B 003AA2B2 003AA2B9 003AA31D 003AA328 003AA33A 003AA3A1
003A99E9 003A9A13 003A9A65 003A9A8F 07D13851 07D13972 07D13BD0 07D13C01 07D13D47
07D119B1 07D11957 07D1196B 07D11979 07D1198E 0310E2D1 08ABE97D 08ABE7C1 08ABEBBE 08ABEC30
00C88D59 00C7CC8C 00C88DF0 00C88F07 00C88FCD 00C8903B 00C89082 00C890B5 00C8938B 00C893E6
00C89418 00C89458 00C8945E 00C8955C 00C8960B 00C89747 00C89781 00C89822 00C8983E 00C8A05F
00C879B1 00C87C06 0852E237 00C89124 00C89155 00C8923A 00C8926B
065426E2 0654294B 0653BF8B 002A591B 0653C3E9 0653C440 0653C446 06371669 063716D1 063720CB 063720DA
00A6B5A8 00A6B629 003538B7 00353EA6 002A554F 002A555A 002A561C 002A5627
05C71CCC 05C71D96 05C71DC9 05C72063 05C72097 05C724ED 05C72506 05C72597 05C72A63 05C737BD
05C70C58 05C70D37 05C70D67 05C70D93 05C712C2 05C712DC 05C712F6 05C71310 05C7132A 05C714C4 05C7150B
05C71BD1 05C63AB4 05C67829 05C6786C 05C67CFD 05C67DE3 05C67E30 05C6821B
05C6A23F 05C6A361 05C6B3FA 05C6B439 05C6B632 05C6B68F 05C6C1B1 05C6CD97 05C6D4EF
05C6E8E4 05C6E9CD 05C6EA07 05C6EA25 05C6F068 05C6F06D 05C6F08F
00C95F80 00C96151 00C95525 00C955A7 00C88A0E 014C2F4D 014C6028 014C6043 00149F6F 0014A055 0014A0E5'''.split()
NAMES = {
'032E6050':'RebindProxySourceHandle', '00D58750':'RebindChildSourceFromAssetRows',
'011BD2B0':'ResetLastWorldSourceRecord', '025DC340':'AcquireReusableSourceRange',
'08740000':'ReclaimPendingPoolRangesAndRepackMetadata', '011AC500':'DropNestedWorkspaceStrongWeakControls',
'07D118E0':'DeleteDetachedChildInstanceMap', '00C88D30':'DeleteShaderGroupInstanceIncludingResourceRows',
'00C95340':'RetireSourceEffectAndMaterialCohort', '00C95C40':'RetireInactiveSourceFeatureCohorts',
'05C80460':'RotateAndReclaimSourceEffectShells', '05C6A210':'BuildSourceCpuRowsAndStartupSlot',
'05C707C0':'BuildSourceEffectAndMaterialResources', '05C71940':'AppendSourceTemplateAndMarkSharedLookup',
'0653C490':'QueueType18ReserveRowsAfterFramePacketCopy',
}
RELOCS = {
0x0A2603C8:{0:0x003AA240,0x8:0x003AA0A0,0x10:0x00D598C0,0x108:0x07D09830},
0x0A38AA80:{8:0x003AA3F0},0x0A38B520:{8:0x003AA3F0},
0x0A38B0A0:{8:0x003AA4A0},0x0A38B6A0:{8:0x003AA4A0},
0x0A38B220:{8:0x003A9E90},0x0A38B820:{8:0x003A9E90},
0x0A38AF20:{8:0x003A9CE0},0x0A38AD80:{8:0x003AA5A0},0x0A38B3A0:{8:0x003A9970},
0x0A295B20:{8:0x00C88D30},
0x0A1BA560:{0x10:0x063E37D0,0x18:0x003A4C50},
0x0A1BA590:{0x10:0x063E3800,0x18:0x003A4C50},
0x0A1BA5C0:{0x10:0x033054C0,0x18:0x003A4C50},
0x0A1BA5F0:{0x10:0x063E3830,0x18:0x003A4C50},
0x0A1BD1A8:{0x20:0x065426C0},0x0A1BCCA8:{0x20:0x014435C0},
0x0A1BCB88:{0x20:0x065358F0},0x0A1BCF08:{0x20:0x0653C3A0},
}


def main():
    p = argparse.ArgumentParser()
    p.add_argument('--source-root', type=Path, default=Path('D:/SkylineVice'))
    args = p.parse_args()
    out = Path(__file__).resolve().parent
    repo = out.parents[2]
    spec = importlib.util.spec_from_file_location('source_split_elf', repo/'tools/census/r52_u4/elf.py')
    if spec is None or spec.loader is None:
        raise RuntimeError('Cannot load source ELF helper')
    elf = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(elf)
    if hashlib.sha256(elf.m).hexdigest() != SHA:
        raise ValueError('ELF identity mismatch; no address guessing permitted')
    if Path(elf.ELF).resolve() != (args.source_root/'_decomp/ps5-retail/eboot.elf').resolve():
        raise ValueError('ELF helper source path mismatch')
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
        n = bisect.bisect_right(starts, site)-1
        if n < 0 or site >= fdes[starts[n]]:
            raise ValueError(f'No FDE at {site:08X}')
        a, b = starts[n], fdes[starts[n]]
        if a not in cache:
            cache[a] = list(elf.cs.disasm(elf.read(a,b-a), a))
        return a, b, cache[a]

    result: dict[str, Any] = dict(kind='static-world-source-resource-splits', baseline=BASE, runtime=RUNTIME,
        elf_sha256=SHA, runtime_observed=False, universal_stock_exclusion_proved=False,
        production_borrow_issuer_exists=False, full_resource_receipt_integration=False,
        all_numeric_recipes_translated=False, installable_complete_writer_plan=False,
        canonical_names_applied=False,
        gate='closed: native publication receipts, source scheduling join and complete mixed numerical recipes still required',
        canonical_text_scope='LF-normalized Git blob bytes; ELF bytes and raw pseudo-C hashes separate',
        extractor_canonical_bytes_sha256=hashlib.sha256(Path(__file__).read_bytes().replace(b'\r\n',b'\n')).hexdigest(),
        entries=[],spans=[],relocations=[],source_files=[],missing_sources=[],original_functions=[])
    for text in dict.fromkeys(SITES):
        site=int(text,16)
        a,b,ins=containing(site)
        k=next((k for k,x in enumerate(ins) if x.address==site),None)
        if k is None:
            k=max(k for k,x in enumerate(ins) if x.address<=site)
        part=ins[max(0,k-2):k+5]
        lo,hi=part[0].address,part[-1].address+part[-1].size
        result['spans'].append(dict(requested=text,aligned=f'{ins[k].address:08X}',
            function_start=f'{a:08X}',function_end=f'{b:08X}',start=f'{lo:08X}',end=f'{hi:08X}',
            bytes=elf.read(lo,hi-lo).hex(),instructions=[elf.fmt(x) for x in part]))
    entry_ids = list(dict.fromkeys([r[1] for r in CONTRACTS]+list(NAMES)))
    for text in entry_ids:
        site=int(text,16)
        a,b,ins=containing(site)
        if site != a:
            raise ValueError(f'{text} is not FDE entry')
        win=[]
        n=0
        for x in ins:
            win.append(x);n+=x.size
            if n>=5:break
        result['entries'].append(dict(va=text,end=f'{b:08X}',length=n,
            bytes=elf.read(site,n).hex(),instructions=[elf.fmt(x) for x in win],
            authorization='fingerprint/request only; no mixed original-body gateway'))
    for point, slots in RELOCS.items():
        for slot,target in slots.items():
            actual=elf.q(point+slot)
            if actual!=target:
                raise ValueError(f'RELA {point+slot:08X}: {actual!r} != {target:08X}')
            result['relocations'].append(dict(point=f'{point:08X}',slot=f'{slot:X}',
                cell=f'{point+slot:08X}',target=f'{actual:08X}'))
    for text in dict.fromkeys(SOURCES):
        path=args.source_root/f'target/pseudoc/{text[:2]}/{text}.c'
        if path.exists():
            data=path.read_bytes()
            result['source_files'].append(dict(path=str(path.relative_to(args.source_root)),
                sha256=hashlib.sha256(data).hexdigest(),lines=len(data.splitlines())))
        else:
            result['missing_sources'].append(str(path.relative_to(args.source_root)))
        start, _, _ = containing(int(text,16))
        if start != int(text,16):
            raise ValueError(f'Source request {text} is not an FDE start; actual {start:08X}')
    # Full original bytes and decoded footprint for selected functions, including
    # those with absent/size-skipped exports. Decoding starts at the real FDE.
    for a,ins in sorted(cache.items()):
        b=fdes[a]; data=elf.read(a,b-a)
        end=ins[-1].address+ins[-1].size if ins else a
        result['original_functions'].append(dict(start=f'{a:08X}',end=f'{b:08X}',
            sha256=hashlib.sha256(data).hexdigest(),bytes=data.hex(),
            decoded_end=f'{end:08X}',linear_decode_complete=end==b,
            instructions=[elf.fmt(x) for x in ins],
            limit='static linear decode; jump-table bytes are not asserted executed instructions'))
    result['source_reset_calls']=[dict(site=f'{s:08X}',kind='call' if call else 'tail')
        for s,call in elf.calls_to(0x011BD2B0)]
    if len(result['source_reset_calls']) != 16:
        raise ValueError('Source reset census changed; inspect every new ingress')
    result['independent_rebind_calls']=[dict(site=f'{s:08X}',kind='call' if call else 'tail')
        for s,call in elf.calls_to(0x032E6050)]
    related_path='docs/engine/native-world-resource-contract/README.md'
    related_revision='ecda5f54487479ff33ba51c188281cc2fa7e8438'
    related_bytes=subprocess.check_output(['git','-C',str(repo),'show',related_revision+':'+related_path])
    result['related_resource_contract']=dict(revision=related_revision,path=related_path,
        canonical_git_bytes_sha256=hashlib.sha256(related_bytes).hexdigest(),
        scope='sibling solved source contract; not runtime imported; primitive implementation dfef2785 independent')
    result['review'] = dict(
        route='Reviewer-Claude, independent read-only original-ELF/source review',
        verified=['six rebind calls and reset stores', '26 constructor/slot cells',
            'child call003A9FBA vs firststore003A9FC6', 'borrowed bit2 constructor mode',
            'type3 raw-delete discrepancy', 'stack512byte slot input and copy order',
            'normal00C95F80 cohort retire call'],
        corrections_joined=['all16 reset calls including proxy full-release/base/tag4 ingresses',
            'tag dispatcher vs tag8-only', '0625AA20 snapshot and mapped-base writers',
            'materials before effects plus owner callback and packed dependency tail',
            'nondeleting child slot0 entries', 'same-class owned00C7D030 producer',
            'shared four-pool08740000 scope', 'FDE source-start assertion and aligned citations'],
        limit='all selected original function bytes locally regenerated after corrections; no second full independent review')
    result['limits']=[
        'No observed race or universal stock exclusion established.',
        'Complete decoded binary footprint does not mean every numerical/material algorithm has been translated.',
        'Native generation in interfaces is issued by an actual owner publication, never synthesized from guest address.',
        'Type3 raw-delete shifted ID invariant remains unproved; preserve operation-specific raw value.',
        'Parent/sibling owns seal/capture operation order, not this source-writer API.',
        'Native effect/material/tag/range/aux producer receipts and exact remaining SMH numerical translation are engineering prerequisites; no whole mixed-body replay.',
    ]
    result['counts']={k:len(result[k]) for k in ['entries','spans','relocations','source_files','missing_sources','original_functions','independent_rebind_calls','source_reset_calls']}
    result['counts']['contracts']=len(CONTRACTS)
    with (out/'contracts.tsv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(FIELDS);w.writerows(CONTRACTS)
    with (out/'hook-plan.tsv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(FIELDS)
        byva={r['va']:r for r in result['entries']}
        for site in dict.fromkeys(row[1] for row in CONTRACTS):
            rows=[row for row in CONTRACTS if row[1]==site]
            row=rows[0]; e=byva[site]
            w.writerow([' + '.join(x[0] for x in rows),site,
                ' | '.join(x[2] for x in rows),'ONE shared semantic owner/request; not installed',
                ' | '.join(x[4] for x in rows),' | '.join(x[5] for x in rows),
                ' | '.join(x[6] for x in rows),' | '.join(x[7] for x in rows),
                'original entry '+e['bytes']+'; operation sites in evidence.json',
                'version resolve and whole-instruction relocate; no original mixed-body trampoline'])
    with (out/'names.tsv').open('w',encoding='utf-8',newline='') as f:
        w=csv.writer(f,delimiter='\t',lineterminator='\n');w.writerow(['va','name','kind','comment'])
        for a,name in NAMES.items():
            w.writerow([a,name,'function','Proposed role alias, not recovered symbol. Preserve meaningful canonical name; add repeatable comment. Static source split t_e2274ffd, baseline '+BASE])
    (out/'evidence.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
    print(json.dumps(result['counts'],indent=2))


if __name__ == '__main__':
    main()
