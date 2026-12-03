"""Reconcile c9 with r24 g6 and byte-pin the row 92/181 follow-up (no execution)."""
import argparse
import collections
import csv
import json
import mmap
from pathlib import Path
import struct

from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_OP_IMM

cli = argparse.ArgumentParser(description=__doc__)
cli.add_argument('workspace', type=Path, help='workspace holding stock ELF and retained evidence')
cli.add_argument('staged_pe', type=Path, help='offline default-attach output')
a = cli.parse_args()
t = a.workspace / 'target'
elf_file = (a.workspace / '_decomp/ps5-retail/eboot.elf').open('rb')
elf = mmap.mmap(elf_file.fileno(), 0, access=mmap.ACCESS_READ)
o, e, n = struct.unpack_from('<Q14xHH', elf, 32)
segments = [struct.unpack_from('<II6Q', elf, o + i * e) for i in range(n)]


def stock(va, size):
    for kind, _, off, base, _, length, *_ in segments:
        if kind == 1 and base <= va and va + size <= base + length:
            return elf[off + va - base:off + va - base + size]
    raise ValueError(f'not file-backed: {va:08X}')


pe_file = a.staged_pe.open('rb')
pe = mmap.mmap(pe_file.fileno(), 0, access=mmap.ACCESS_READ)
nt, = struct.unpack_from('<I', pe, 0x3c)
assert pe[nt:nt+4] == b'PE\x00\x00'
sections, = struct.unpack_from('<H', pe, nt + 6)
header_size, = struct.unpack_from('<H', pe, nt + 20)
sec = nt + 24 + header_size


def staged(va, length):
    rva = va + 0x10000
    for i in range(sections):
        _, base, size, offset = struct.unpack_from('<4I', pe, sec + i * 40 + 8)
        if base <= rva and rva + length <= base + size:
            return pe[offset + rva - base:offset + rva - base + length]
    raise ValueError(f'not file-backed: {rva:08X}')


md = Cs(CS_ARCH_X86, CS_MODE_64)
md.detail = True


def ins(va):
    return next(md.disasm(stock(va, 15), va, 1))


def directs(sites):
    for site, target in sites.items():
        i = ins(site)
        assert i.mnemonic == 'call' and i.operands[0].type == CS_OP_IMM and i.operands[0].imm == target
        assert staged(site, i.size) == i.bytes, f'already claimed call {site:08X}'


directs({0x0299DC8F: 0x01BCBCD0, 0x069A02BB: 0x00C87990,
         0x03745536: 0x03745CE0, 0x03746167: 0x00920B80})
for addr in (0x01BCBCD8, 0x002F2630, 0x0354A3C7, 0x0354D31B):
    assert staged(addr, 1) == b'\xe9', f'owner absent at {addr:08X}'
assert stock(0x0299DC35, 10).hex() == '48bf8992291ffb984600'
for addr, expected in ((0x0299DC4A, 'c70601000100'), (0x0299DC5A, 'c74606011cff00'),
                       (0x0299DC6A, 'c70080808080'), (0x0299DC70, '48c7410804000000'),
                       (0x0299DC94, '4883c410'), (0x0299DC98, '48890599d35709')):
    assert stock(addr, len(bytes.fromhex(expected))).hex() == expected
assert stock(0x0699CB1C, 5).hex() == 'e86fb5d6fc'
assert bytes((v + 0x58 - i) & 255 for i, v in enumerate(stock(0x09D76F3C, 25))) == b'platformcrc:/data/levels\x00'
assert bytes((v + 0x5D - i) & 255 for i, v in enumerate(stock(0x09E1F851, 27))) == b'common:/shaders/sga_spsdb/\x00'
assert struct.unpack_from('<QQQ', elf, 0x0B8AA700) == (0x0A3D90D8, 8, 0x00121560)


def rows(path):
    with path.open(encoding='utf-8-sig', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


prior = rows(t / 'census/r24-gates-g6.tsv')
menu = rows(t / 'census/menu-path-tree.tsv')
obs_indirect = rows(t / 'census/menu-x1-indirect.tsv')
producer = rows(t / 'rendermap/menu-x1/report/producer-first-hit.tsv')
boundary = rows(t / 'rendermap/menu-x1/report/boundary-hits.tsv')
worklist = rows(t / 'rendermap/menu-x1/report/worklist.tsv')
assert len(obs_indirect) == 131 and producer and worklist
r92, r181 = '0654D070', '069A1160'
assert {r['producer_va'] for r in menu if r['root_kind'] == 'scheduler-row:92'} <= {r['site_elf'] for r in prior if r['root'] == r92}
assert not any(r['root_kind'] == 'scheduler-row:181' for r in menu)
assert any('svtr:sample:1201062:chain:0' in r.values() and any('0354A0F0@0354A304' in v for v in r.values()) for r in boundary)
fields = list(prior[0])
for row in prior:
    row['pkg'] = 'c9'


def update(site, old_kind=None, **changes):
    matched = [r for r in prior if r['site_elf'] == site and (old_kind is None or r['kind'] == old_kind)]
    assert len(matched) == 1, (site, old_kind)
    matched[0].update(changes)


def add(root, site, function, kind, owner, condition, evidence, status, note, observed='static'):
    prior.append(dict(zip(fields, ('c9', root, site, function, kind, owner, condition, evidence, observed, status, note), strict=True)))


P = 'prim/startup_prim_texfamily.rs'
update('0299DC8F', old_kind='uncovered', **{'kind': 'native', 'owner': P + ':604/1769', 'condition': 'BF1A670 non-null; exact return 0299DC94, tagged fresh 1x1 format 1C, flag 8, cfg source/span=stack/4 and no borrowed backing', 'fix_status': 'closed', 'note': 'The shared 01BCBCD8 owner uploads authored bytes; stack dies after the call, upload queue retains VkImage, sampled token published before RAX is stored to BF1B038.'})
update('0654D8E6', note='Only slab ownership flag bit0 and a nonnull old backing enter; native slab leaves no address. Main startup heap vptr 0A3D90C8 +10 relocates to 00121560, a candidate only for this live receiver. Witness old base E3BD420, owner flag E3BD438, TLS allocator, vptr and +10 target for the stock arm.')
update('0654D9E7', note='Mounted-device open, not allocator: for common:/shaders/sga_spsdb/ candidates, capture R14 receiver/vptr, +10 target, RSI formatted path and RAX handle (-1 retries).')
update('0654DA43', note='Wrapper [R14]/[R14+8] provides device and handle for +A0 length. Witness receiver vptr/target and EAX size (zero takes 0654EBB2).')
update('0654DA73', note='Temporary CPU buffer allocator from 0E7911B0, vptr +0, RSI=signed returned size, EDX=16. Witness receiver/vptr, target and returned address (null keeps buffered stream fallback).')
update('0654DA94', note='The same wrapped device handle reads ECX bytes into RDX; witness vptr +58 actual target, destination/span and EAX before +24/+28 publication; SPS1 parse can still fall back.')
update('0699CB1C', note='Static literal platformcrc:/data/levels proven at 0699CAE1..CB1A. Witness selected 03708090 PMT record, slot target and exact 014CA090 backing shape; preserve C31E7B8=1 after return.')
update('00573507', note='Direct tail jmp RAX, RAX=[original RDI]; EDI/ESI are original ESI/EDX. Witness candidate record RDI at 00573500, index pair, and exact RAX at 00573507; not a vtable load.')
update('059AD9B5', note='The selected mode-zero tail sets EDI=0. Once 00A6BE20 is entered, its initial +18 calls at BF55/BF65/BF75/BF85/BF95 read distinct E551220/+8/.../E551240 receivers; selecting zero does not eliminate them. Witness exact loaded receivers, vptrs and targets, and which descendants can reach GPU sinks.')
update('0354A781', note='Witness BA50 shell, +50/+54, aliases-published status, BA60 record/range, W/M, ctx+1E690 and recorder generation/receipt. Also dump C36C2A4 semantic and its computed +39C0+8*(semantic>>2) slot; if nonzero verify first downstream reader and actual published descriptor.')
update('0354D615', note='Witness C36C2D0 generation, W/M, C36C2C0 pending, ctx+1E690 and receipt per epoch. If deferring to 0354D6CD, capture subsequent [C35A0B0+0x808*E6B6FEC+1428C] work count and C36C324 selected work; leaving pending set does not establish safety of later reads.')
for site, spec in {
    '0354AB6F': 'groups=(31,17,C36C2BC); C2A2/BA48 plus C290 selector C299',
    '0354AE19': 'groups=((C36C2B8>>3)+1,same,C36C2BC); C290/C299 and BA60 transition',
    '0354D139': 'copy context TLS[-0x28], source/destination requests [RBP-7A0]/[RBP-760], BA20 atlas planes and packed job coordinates; loop continues D13E',
    '0354DB7B': 'groups=(R14D,R14D,C36C2BC-1); selected C35A0B0+14288 record and C2D0/C310/C318',
    '0354DE05': 'groups=(C36C2B8>>3,same,C36C2BC); C310/C318 and paged image generation',
    '0354DFAD': 'groups=(R14D,R14D,1); distinct C2D0 transition and context, not the setup shader',
    '0354E54F': 'live group counts and C2D0/C310/C318 selection after C324 job work; preserve command accounting at E554',
}.items():
    update(site, note=spec + '; witness actual branch/job count, exact bound stage identity and access/range, first consuming submit and retirement. No proof this arm ran on menu-x1.')
add(r92, '0654D911', 'Release old archive backing', 'native', 'attach_ps5_arena.py:2666', 'zero guest backing calls native retirement; distinct nonzero stock path', 'menu-x1 boundary-hits:310, svtr:sample:5434; original call 008CF900', 'closed', 'Observed old stock path reaches sceAmprAmmCommandBufferUnmapToPrt. Do not equate that with runtime admission of this native owner.', 'observed')
add(r181, '03746167', 'Terrain warmup inner compute dispatch', 'uncovered', 'no installer for 03745536/03746167', '03745536 enters 03745CE0 with atlas BA20, [B9F0+8]+28 source, EDX=ECX=0; shader-state setup precedes dispatch', 'menu-x1 boundary-hits:451, svtr:sample:1201062, observed caller PCs on final bytes of CALL', 'open', 'Witness 03745536 live RDI/RSI source/destination, context, formats, extents, mip and stage selected at 03745F32 plus RDI/ESI/EDX/ECX at 03746167; identify native recorder/receipt and later copy ordering. Native 03745721/03745CA4 are later copies and do not replace this compute step.', 'observed')
add(r181, '0299DC98', 'River seed backing publication', 'stock-safe', 'stock', 'after original return 0299DC94, writes RAX without interpreting descriptor', 'stock 48890599d35709', 'closed', 'Use old CPU store for both image and original NULL result.')
for site in ('00CDFBD2', '00F3CA4D', '00F3CAE3', '0116C5F0', '029465CD', '0595CDC5'):
    add(r181, site, 'River seed identity comparison', 'stock-safe', 'stock', 'compares owner pointer identity, not console alias', f'ELF RIP xref BF1B038 at {site}', 'closed', 'Only this comparison is certified; downstream binding is distinct.')
add(r181, '01183C1C', 'Return river seed backing', 'uncovered', 'consumer not proven', 'returns BF1B038 for matching material lookup', 'ELF RIP xref then ret at 01183C23', 'open', 'Witness immediate caller/return chain and first actual +28 inline sampled record consumer, then verify token lookup and same-queue lifetime. Do not equate CPU pointer comparison with sampling.')
add(r181, '069A02BB', 'River seed backing release', 'native', P, 'non-null BF1B038 decrements root reference; last ref retires through shared texfamily', 'stock direct 00C87990, then BF1B038=0', 'closed', 'Shared upload, binding and retire leases are separate from CPU cell lifecycle.')

out = t / 'census/r25-gates-c9.tsv'
prior.sort(key=lambda r: (r['root'], r['site_elf'], r['kind']))
with out.open('w', encoding='utf-8', newline='') as f:
    writer = csv.DictWriter(f, fieldnames=fields, delimiter='\t', lineterminator='\n')
    writer.writeheader()
    writer.writerows(prior)
assert rows(out) == prior
assert len({(r['root'], r['site_elf'], r['kind']) for r in prior}) == len(prior)
print('Gate distributions:', len(prior), collections.Counter((r['kind'], r['fix_status']) for r in prior))
print('Per root:', collections.Counter((r['root'], r['fix_status']) for r in prior))

names = {
    '0299DC8F': 'CreateRiverFallbackSeedTextureCall', '0299DC98': 'PublishRiverFallbackSeedBacking',
    '01183C1C': 'ReturnRiverFallbackSeedBacking', '069A02BB': 'ReleaseRiverFallbackSeedBackingCall',
    '0654D9E7': 'OpenMountedSpsPresetCandidate', '0654DA43': 'QueryMountedSpsPresetLength',
    '0654DA73': 'AllocateMountedSpsPresetReadBuffer', '0654DA94': 'ReadMountedSpsPresetBytes',
    '03746167': 'DispatchTerrainAtlasWarmupKernelCall', '0354D139': 'CopyTerrainAtlasJobRegionsCall',
}
entries = []
queue = dict(database='_decomp/ps5-retail/retail.i64', mapping='PE RVA = ELF VA + 0x10000',
             applied=False, package='r25-c9', entries=entries)
for site, name in names.items():
    row = next(r for r in prior if r['site_elf'] == site)
    entries.append(dict(elf_va=f'0x{site}', name=name,
        action='propose_name_preserve_existing_meaningful_name',
        expected_elf_head_hex=ins(int(site, 16)).bytes.hex(), evidence=row['note']))
(t / 'ida-queue-r25-c9.json').write_text(json.dumps(queue, indent=2) + '\n', encoding='utf-8')
print('Verified original and staged byte anchors; wrote', out, 'and', len(entries), 'IDA proposals')
