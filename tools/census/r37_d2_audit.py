"""Reconcile v3's two row-189 stages against a checked r21 attach, without running retail.

Usage: py -3.12 -B tools/census/r37_d2_audit.py D:/SkylineVice/target
Inputs in wk-r37-d2: r21-byte-audit.exe, ida-walk.json (r37_d2_ida_walk.py).
Outputs: original merge keys + decisions in census/r37-gates-d2.tsv, IDA queue,
and per-site byte/call/CFG evidence in wk-r37-d2/site-evidence.tsv.
"""

import argparse
import bisect
import csv
import json
import mmap
import re
import struct
from collections import Counter, defaultdict
from contextlib import ExitStack
from pathlib import Path

import capstone as cs
import pefile

ROOTS = ('03C5E130', '03C589F0')
COUNTS = dict(zip(ROOTS, (263, 200)))
FIELDS = 'pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note'.split()
# These four calls are the first immediate color roots. The original source has
# EDI=ESI=R9D=0, flags=0x88, one mip, single sample (wire=0), f13=0;
# formats 0x18/0x1A and a 3D extent with depth 0x44. No seed/borrowed storage.
IMMEDIATE = {
    0x06414D97: (0x06414DFA, 0x1A, 0x0BE454C0, 0x0BE454D0),
    0x06414E5D: (0x06414EC0, 0x18, 0x0BE454E0, 0x0BE454F0),
    0x06414F23: (0x06414F86, 0x1A, 0x0BE454C8, 0x0BE454D8),
    0x06414FE9: (0x0641504C, 0x18, 0x0BE454E8, 0x0BE454F8),
}
RELEASES = {
    0x002EE0F9: (0x002F2630, 'Shared texfamily backing retirement by exact backing identity; original destructor still frees the CPU record.'),
    0x002EE199: (0x002F2630, 'Shared texfamily backing retirement by exact backing identity; original destructor still frees the CPU record.'),
    0x030068B2: (0x01BCBAB0, 'Rawview retirement entry and texfamily +0xA token test; native record retirement skips pool release and rejoins 01BCBB6B. Stock/null retains original behavior.'),
    0x030069FA: (0x01BCBAB0, 'Rawview retirement entry and texfamily +0xA token test; native record retirement skips pool release and rejoins 01BCBB6B. Stock/null retains original behavior.'),
}
WALK_WITNESSES = {
    0x000AF000: '03DA6156 exact sender and resulting pending span/context at 000AF115',
    0x000AF150: '013172C2 caller, aggregate queue write cursor/context before 000AF265',
    0x000B44E0: '011F7771 context, span begin/end and linked-list head; at sink record live packet count/descriptor cursor',
    0x0022AA90: '000B4585 submit context with nonempty span; at sink record exact branch and RIP pool word or nested call args',
    0x0023B010: '0022B43C context and normalized queue cursor/count; at sink record first/end and count before flush',
    0x0023F890: '0022B662 backing, backing+0x12 ID, E7BBC50 capacity; inspect original record if admitted',
    0x00240C50: '00232185 writer context and pending list identity; at sink record RIP pool word',
    0x00240EF0: '0022C64E matching submit context and resource arguments; at sink record operation branch/record extent',
    0x00252080: '0024370A selected op and context; at sink record the arguments to the deferred/rollover child',
    0x00253390: '0022D871 ACB context and enabled native queue contract; at sink record command/bank plus event or range words',
    0x002546C0: '011F7BF7 context and drain count argument before submit',
    0x002546E0: '000B45F1 matching command span/context; at sink record native admission/string and record operands',
    0x00265A60: '0022F05B queue/event context; at sink record count/scope and selected continuation',
    0x002EDA50: '00C7ADF9 receiver, its backing/ownership and original return',
    0x009308D0: '01964DF3 camera binding entered with camera state and active TLS ctx; the 0196D630 PE UD2 blocks this child',
    0x00C81BD0: '00C83EE6 alias factory RDI/RDX backing and prior plus backing flags/format, then first native binding use',
    0x00C82A60: '00C7AD57 receiver and 00C83EE6 alias factory arguments; existing tail-B arm is caller-qualified',
    0x00C88D30: '00CD1604 receiver and pool arm/backing/ownership before the first inlined release',
    0x00C94A80: '02D6A3DB receiver/prior backing and the 00C94B85 retirement classification',
    0x00CD1530: '00CD1604 selected stream job and receiver/backing identity',
    0x011C26F0: '011CBC38 completion record and 011C2FC3 RDI/RSI/RDX/RCX/R8/R9 plus prior/flags before structured allocation',
    0x011F7180: '01964ED6 camera ctx and mode; 011F7255 queue occupancy and 011F7771 begin/end/span owner',
    0x01316EF0: '011F7B77 ACB ctx and ticket; inspect selected native/stock path and first nonempty span',
    0x0158DA20: '0131701E caller and ticket ctx; capture queued engine batch, not encoded packets',
    0x01963F50: '019654D4 source and [copy+0x714]; then 01964DF3 camera pointer, constants and owner context or 01964ED6 rollover',
    0x0196D630: '01964DF3 camera pointer/fields and renderer TLS ctx at the caller; 0196D630 is an unconditional staged trap, not native',
    0x0249FFB0: '013175B1 waiter record, label owner, expected value and native ACB ctx',
    0x02D6A2F0: '01BD8041 job/object and 02D6A3DB released backing identity',
    0x03004DA0: '03005990 cfg words and returned backing, 0300631C normalized record and donor identity; exact native borrowed-placement admission still pending',
    0x03DA6050: '011F7998 engine sender and span context before 03DA6156',
    0x040A7040: '01965101 camera/pipeline state and selected renderer ctx before submit',
    0x08524B60: '00CC530C engine ticket, submitted completion generation and count',
    0x08524CC0: '0158DD54 aggregate ACB ticket, context, span begin/end and matching native submission generation',
}


def load_tsv(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        return list(csv.DictReader(stream, delimiter='\t'))


def save_tsv(path, rows, fields):
    with path.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, fields, delimiter='\t', lineterminator='\n', extrasaction='ignore')
        writer.writeheader()
        writer.writerows(rows)


class Images:
    def __init__(self, stack, target):
        elf = target.parent/'_decomp/ps5-retail/eboot.elf'
        self.elf = stack.enter_context(mmap.mmap(stack.enter_context(elf.open('rb')).fileno(), 0, access=mmap.ACCESS_READ))
        self.images = []
        for p in (target/'ps5-boot-current/retail.exe', target/'wk-r37-d2/r21-byte-audit.exe'):
            mem = stack.enter_context(mmap.mmap(stack.enter_context(p.open('rb')).fileno(), 0, access=mmap.ACCESS_READ))
            self.images.append((mem, pefile.PE(str(p), fast_load=True)))
        off = struct.unpack_from('<Q', self.elf, 32)[0]
        sz, n = struct.unpack_from('<HH', self.elf, 54)
        self.segments = [struct.unpack_from('<II6Q', self.elf, off+i*sz) for i in range(n)]
        self.md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
        self.md.detail = True

    def stock(self, va, length):
        for kind, _, pos, start, _, size, _, _ in self.segments:
            if kind == 1 and start <= va and va + length <= start + size:
                lo = pos + va - start
                return self.elf[lo:lo+length]
        raise ValueError(f'not file-backed: {va:x}')

    def pe(self, which, va, length):
        mem, pe = self.images[which]
        off = pe.get_offset_from_rva(va+0x10000)
        return mem[off:off+length]

    def ins(self, va, length=15, count=0):
        return list(self.md.disasm(self.stock(va, length), va, count))

    def hook(self, va, start=b'\xe9'):
        return self.pe(1, va, len(start)) == start and self.pe(0, va, 8) != self.pe(1, va, 8)


def describe(ins):
    return f'{ins.mnemonic} {ins.op_str}'.strip()


def relative_target(ins):
    return ins.operands[0].imm if (ins.mnemonic in ('call', 'jmp') and ins.operands[0].type == cs.x86.X86_OP_IMM) else None


# Capstone classifies reads of flags separately from writes. A MOV between a
# CMP and its Jcc must not be reported as the branch predicate.
FLAG_WRITES = 0
for _flag in dir(cs.x86):
    if _flag.startswith(('X86_EFLAGS_MODIFY_', 'X86_EFLAGS_RESET_', 'X86_EFLAGS_SET_', 'X86_EFLAGS_UNDEFINED_')):
        FLAG_WRITES |= getattr(cs.x86, _flag)


class Flow:
    def __init__(self, blocks, image):
        self.image = image
        self.blocks = {start: (end, succ) for start, end, succ in blocks}
        self.order = sorted(self.blocks)
        pred = defaultdict(set)
        for src, (_, edges) in self.blocks.items():
            for dest in edges:
                pred[dest].add(src)
        root = self.order[0]
        self.dom = {x: set(self.order) if x != root else {root} for x in self.order}
        changed = True
        while changed:
            changed = False
            for x in self.order[1:]:
                n = {x}.union(set.intersection(*(self.dom[p] for p in pred[x]))) if pred[x] else {x}
                if n != self.dom[x]:
                    self.dom[x] = n
                    changed = True
        self.pred = pred

    def gates_at(self, va):
        start = self.order[bisect.bisect_right(self.order, va)-1]
        if not start <= va < self.blocks[start][0]:
            raise ValueError(f'{va:08X} outside function blocks')
        gates = []
        for anc in sorted(self.dom[start]):
            end, children = self.blocks[anc]
            if len(children) != 2 or anc == start:
                continue
            unique = [c for c in children if c in self.dom[start] and self.pred[c] == {anc}]
            if len(unique) != 1:
                continue
            ins = self.image.ins(anc, end-anc)
            if len(ins) < 2 or not ins[-1].mnemonic.startswith('j'):
                continue
            jump = ins[-1]
            flags = next((i for i in reversed(ins[:-1]) if i.eflags & FLAG_WRITES), None)
            pred = f'flags from {flags.address:08X} {describe(flags)}' if flags else 'flags set in predecessor'
            taken = unique[0] != end
            gates.append((jump.address, f'{jump.address:08X} {jump.mnemonic} {"taken" if taken else "fallthrough"} ({pred})'))
        return f'{start:08X}', [value for _, value in gates[-3:]]


def address(va):
    return f'{va:08X}'


def context_value(context, pattern):
    return next((m[0].strip() for _, line in reversed(context) if (m := re.match(pattern, line or ''))), '')


def judge(row, site, func, sink, actual, context, block, gate, image):
    pc = address(site)
    witness = 'witness'
    kind = 'uncovered'
    owner = row['owner']
    if site in RELEASES:
        cut, note = RELEASES[site]
        assert sink == actual == cut and image.hook(cut)
        if cut == 0x01BCBAB0:
            assert image.hook(cut + 0xA)
        return 'closed', 'native', 'prim_texfamily (+ prim_rawview for descriptor retire)', note
    if row['root'].endswith(ROOTS[0]):
        return witness, kind, owner, (
            f'At 03C5E14E capture EAX & 0x3FFFFF for key 0C9AD40B69506190 (hit skips drain at 03C5E18D); on miss capture 03C5E19A retry EAX and drain thread. '
            f'If that row thread reaches {pc}, capture {WALK_WITNESSES[func]}. A stock menu-x1 PC or an armed-silent r34-b sample does not identify this caller.'
        )
    if site in IMMEDIATE:
        view, fmt, root, alias = IMMEDIATE[site]
        assert image.hook(0x01BC6540) and actual == sink == 0x01BC6540
        assert image.stock(site-7, 7) == bytes.fromhex('6a006888000000')
        return 'closed', 'native', 'prim_texfamily immediate root', (
            f'Key, tag and cfg zero; opt 0x88, 3D 0x44 slices/depth, format {fmt:02X}, mip=1, no MSAA; '
            f'return {site+5:08X} absent from EXISTING_ARM_RETURNS. Existing 3D image and inline sampled view owner; stock publishes root {root:08X} and calls {view:08X} for alias {alias:08X}. '
            'This closes only the root operation for valid extents and supported Vulkan format features; no view consumer or title execution claimed.'
        )
    explicit = {
        0x03C58AAD: ('owner-refusal', 'prim_texfamily state block; 02C1F370 0x104 has no auxiliary view; callsite-specific indirect-lighting bridge does not cover it', '03C58AAD and 03C58AB2: shell BE3CE20 +08/+12/+18, cfg @r8 +00/+08/+10/+18, count D6 stride 10 kind 1 flags 104, AL after copy; distinguish preexisting, native state + engine payload, and backing consumer'),
        0x03C58B0B: ('owner-refusal', 'prim_texfamily state block; 02C1F370 0x104 has no auxiliary view; callsite-specific indirect-lighting bridge does not cover it', '03C58B0B and 03C58B10: shell BE44C90 +08/+12/+18, cfg @r8 +00/+08/+10/+18, count 7E3 stride 10 kind 1 flags 104, AL after copy; identify first native/stock backing consumer'),
        0x03C5993D: ('uncovered', '02F38DC0 named completion registry: existing BVH marker caller arms do not claim this call', '03C5993D cell BE44D58 / hash D1C493E9 / kind 1 / policy 2; 02F38E9F pool base E3BEF00 and owner at publication; first word consumer and retirement. Runtime/ABI owner needed if reached'),
        0x03C59958: ('uncovered', '02F38DC0 named completion registry: existing BVH marker caller arms do not claim this call', '03C59958 cell BE44D60 / hash 8EFB512F / kind 2 / policy 1; 02F38E9F pool base E3BEF00 and owner at publication; first word consumer and retirement. Runtime/ABI owner needed if reached'),
        0x08541F87: ('uncovered', '02F3FB60 embedded buffer factory; row188_189 parent route excludes 03C58E59', '03C58E54/03C58E59 shell BE44DB8, flags=01, count 100 stride 14, AL and shell+18/+28; 08541F87 backing at 08516B20 release and ownership; preserve original false/TLS assertion'),
    }
    if site in explicit:
        kind, owner, note = explicit[site]
        status = 'open' if site in (0x03C5993D, 0x03C59958) else witness
        return status, kind, owner, f'Capture {note}.'
    if func == 0x025D3360:
        return witness, 'owner-refusal', 'row189/template + row180 G5/C08 overlapping roots and prim_rawview', (
            f'At {pc} capture [rbp+8] (must be 03C58D84 or 03C58E10 for this stage), RDI root/+08/+0C/+18, RSI request and RDX prior, then result at {site+5:08X}. '
            'Both row189 template parents 025D4A0B/025D66FE exclude this stage. r34-b g14 same-PC hits are not validated as either row189 parent.'
        )
    if func in (0x03DE51A0,0x03E47AE0,0x08516EF0,0x08516F70):
        return witness, kind, owner, (
            f'At 03C58CAB capture prior slots BE45790/98/A0/A8, then confirm taken cleanup branch 064149C7 or 064149D8. '
            f'If {pc} is reached, capture view/backing identity, +0x18 token/pool word and matching retirement owner; 064149E0 also has a later recreation caller 06419A65.'
        )
    assert func == 0x064149E0
    path = f'CFG block {block}' + (f'; dominating edge(s): {" / ".join(gate)}' if gate else '')
    if sink == 0x01BC6540:
        key = context_value(context, r'(?:xor +edi, edi|mov +edi, .*)')
        recipe = context_value(context, r'mov +dword ptr \[rcx\+6\], .*')
        owner = 'prim_texfamily key=0 / prim_keyedtarget publication at 01BC6691 for keyed roots'
        note = f'{path}; {key or "key defined before local window"}; {recipe or "wire assembled by enclosing branch"}. Capture {pc} EDI key, RDX prior, RCX 14-byte descriptor (w/h/depth-or-layers/kind/fmt/tile/samples/mips/flags), R9 cfg and RAX at {site+5:08X}; for keyed roots join keyedroot_publish ret={site+5:08X}, backing identity and row252 planner drain.'
    elif sink in (0x01BC9780,0x01BCA490):
        owner = 'prim_textureview / prim_texfamily; row252 drains stock deferred recipes for admitted keyed backing'
        note = f'{path}. At {pc} capture RDI backing (+0x10 flags, +0x30 tag2 node, +0x38 desc), RSI request words and RDX prior; RAX at {site+5:08X}, row252 list/materialization if keyed. Distinguish immediate-native view from stock deferred CPU registration; trace first bind independently.'
    elif sink in (0x025D58D0,0x0135DB40):
        owner = 'prim_grid_roots / prim_rawview; 0641xxxx grid returns not enrolled'
        values = 'count/stride/kind, RCX seed descriptor, R8 flags/R9 mode plus stack tag/alt/prior' if sink == 0x025D58D0 else 'root (+08 count/+0C stride/+18 storage), request first/count and RDX prior'
        note = f'{path}. At {pc} capture {values}; RAX at {site+5:08X}; trace its publication to first upload/dispatch/bind before choosing shared root admission and raw alias lowering.'
        if site in (0x06415823, 0x06415855):
            note += ' BE45580 embedded +0x28 is passed to virtual +0xD8 at 0164F942, 01653618 and 06427758 (capture target and binding slot BE454B0). BE45588 explicit alias flows to ctx+0x39C0 slot selected by BE45478 at 06427E2E (capture before first real bind); 06423646..064236B5 retires both cells.'
            return 'open', kind, owner, note
        return witness, kind, owner, note
    else:
        vals = {0x0386A690:'key, selector, descriptor, prior, planner identity and view kind',0x014C9990:'count/stride/flags, source span and first consumer after publication'}
        note = f'{path}. At {pc} capture {vals[sink]}; RAX at {site+5:08X}. Match native owner before closing.'
    return witness, kind, owner, note


NAMES = {
    0x03C5E130: ('CacheParticleAssetByKeyOnModeTwo', 'Mode 2: resolve key 0C9AD40B69506190 through 03C5E1B0; masked 0x3FFFFF misses, calls DrainRetailStreamingCompletions(0xFFFF), retries. Publishes table record to E7912B0. Only static; row189 not reached in r34-witness-b.'),
    0x03C5E1B0: ('LookupParticleAssetIndexByKey', 'Hash chain E792438/E792428, 0x3FFFFF miss sentinel, 0397F1E0 validates candidate before index returned. Asset class remains inferred.'),
    0x03C5E158: ('BranchToParticleAssetDrainOnMiss', 'Only direct ingress to the inherited d2 streaming descendants: masked lookup result == 0x3FFFFF takes drain at 03C5E18D; a hit skips the drain.'),
    0x03C589F0: ('InitializeParticleAmbientAndVolumeResourcesByMode', 'Mode 2 constructs BE3CE20/BE44C90 seeded engine-buffer blocks, invokes volume bank 064149E0, initializes typed triples and publishes named completion records; other modes take 0252FE80. Role inferred from the producer and verified xrefs, not a title execution.'),
    0x06414960: ('ReleaseVolumeResourceRebuildPairs', 'Releases prior view/root pairs at BE457A0/790 and BE457A8/798, null-guarded; called by initial 03C58CAB and recreation 06419A34.'),
    0x064149E0: ('BuildVolumeTextureAndGridResourceBank', 'Callers 03C58CE0 (row189 mode 2) and 06419A65 (rebuild). Inputs receiver+140/+18C/+194/+1F8/+1FC and optional extent callback at [B3D2150]. Static bank includes 3D and 2D immediate/keyed texture roots, typed-grid roots and aliases.'),
    0x03C58CE0: ('ConstructRow189VolumeBank', 'Receiver from [[E76F510]+8] and virtual accessor slot +0x50 (known 01D2B6B0 matched by inline arm), then +0x410. Continuation 03C58CE5.'),
    0x06415823: ('CreateVolumeOneElementGridRoot', '025D58D0(count=1,stride=8,kind=1,flags=0x88,no seed,prior=[BE45580]); stores BE45580 at 06415844, alias 06415855 -> BE45588. Return 06415828 is not in the installed shared grid-root allowlist.'),
}


# Cold, stage-local discriminators. Do not blanket-break all the downstream
# shared consumers while the title drains startup. The ledger names the
# extra data needed on a selected nonempty branch.
PROBES = (
    (0x03C5E14E, 'particle_key_lookup', [('index', '%x', '@eax & 0x3fffff', '')]),
    (0x03C5E18D, 'particle_drain_ingress', [('class', '%x', '@edi', '')]),
    (0x03C5E19A, 'particle_key_retry', [('index', '%x', '@eax & 0x3fffff', '')]),
    (0x03C5E180, 'particle_asset_publish', [('object', '%p', '@rax', '')]),
    (0x03C58AAD, 'ambient_seed_a', [('shell', '%p', '@rdi', ''), ('old_count', '%x', 'dwo(@rdi+8)', '$vvalid(@rdi,0x20)'), ('seed', '%p', 'poi(@r8)', '$vvalid(@r8,0x20)'), ('bytes', '%p', 'poi(@r8+8)', ''), ('borrow', '%p', 'poi(@r8+0x10)', ''), ('registry', '%p', 'poi(retail+0x0e3c51e0)', '$vvalid(retail+0x0e3c51e0,8)')]),
    (0x03C58AB2, 'ambient_seed_a_result', [('al', '%x', '@al', ''), ('backing', '%p', 'poi(retail+0x0be4ce38)', '$vvalid(retail+0x0be4ce38,8)')]),
    (0x03C58B0B, 'ambient_seed_b', [('shell', '%p', '@rdi', ''), ('old_count', '%x', 'dwo(@rdi+8)', '$vvalid(@rdi,0x20)'), ('seed', '%p', 'poi(@r8)', '$vvalid(@r8,0x20)'), ('bytes', '%p', 'poi(@r8+8)', ''), ('borrow', '%p', 'poi(@r8+0x10)', '')]),
    (0x03C58B10, 'ambient_seed_b_result', [('al', '%x', '@al', ''), ('backing', '%p', 'poi(retail+0x0be54ca8)', '$vvalid(retail+0x0be54ca8,8)')]),
    (0x03C58CAB, 'volume_prior', [(f'prior_{va:08X}', '%p', f'poi(retail+0x{va+0x10000:08x})', f'$vvalid(retail+0x{va+0x10000:08x},8)') for va in (0x0BE45790, 0x0BE45798, 0x0BE457A0, 0x0BE457A8)]),
    (0x03C58CE0, 'volume_receiver', [('receiver', '%p', '@rdi', ''), ('scale', '%x', 'dwo(@rdi+0x140)', '$vvalid(@rdi,0x200)'), ('levels', '%x', 'dwo(@rdi+0x18c)', ''), ('unclamped', '%x', 'by(@rdi+0x194)', ''), ('w', '%x', 'dwo(@rdi+0x1f8)', ''), ('h', '%x', 'dwo(@rdi+0x1fc)', ''), ('adjust', '%p', 'poi(retail+0x0b3e2150)', '$vvalid(retail+0x0b3e2150,8)')]),
    (0x064150B2, 'volume_first_keyed', [('key', '%x', '@edi', ''), ('prior', '%p', '@rdx', ''), ('desc0', '%p', 'poi(@rcx)', '$vvalid(@rcx,0xe)'), ('desc8', '%x', 'dwo(@rcx+8)', ''), ('descC', '%x', 'wo(@rcx+0xc)', '')]),
    (0x06415823, 'volume_first_grid', [('count', '%x', '@edi', ''), ('stride', '%x', '@esi', ''), ('kind', '%x', '@edx', ''), ('flags', '%x', '@r8d', ''), ('prior', '%p', 'poi(@rsp+0x10)', '$vvalid(@rsp+0x10,8)')]),
    (0x06415828, 'volume_first_grid_result', [('root', '%p', '@rax', '')]),
    (0x03C58D7F, 'volume_triple_a', [('shell', '%p', '@rdi', ''), ('source', '%p', 'poi(@r9)', '$vvalid(@r9,0x20)'), ('bytes', '%p', 'poi(@r9+8)', '')]),
    (0x03C58E0B, 'volume_triple_b', [('shell', '%p', '@rdi', ''), ('source', '%p', 'poi(@r9)', '$vvalid(@r9,0x20)'), ('bytes', '%p', 'poi(@r9+8)', '')]),
    (0x03C58E59, 'volume_embedded_result', [('al', '%x', '@al', ''), ('shell', '%p', 'poi(retail+0x0be54db8)', '$vvalid(retail+0x0be54db8,8)')]),
    (0x03C5993D, 'volume_completion_a', [('cell', '%p', '@rdi', ''), ('base', '%p', 'poi(retail+0x0e3cef00)', '$vvalid(retail+0x0e3cef00,8)')]),
    (0x03C59958, 'volume_completion_b', [('cell', '%p', '@rdi', ''), ('base', '%p', 'poi(retail+0x0e3cef00)', '$vvalid(retail+0x0e3cef00,8)')]),
)


def cold_witnesses(image):
    yield '$$ Round 37 d2 cold row-189 probes. Each valid site clears itself after a hit.'
    yield '$$ Generated from original ELF and current attach. AMD64 disassembly only.'
    yield '.echo R37_D2_WITNESS_PROFILE'
    for number, (va, tag, fields) in enumerate(PROBES, 9730):
        pc = f'retail+0x{va+0x10000:08x}'
        stock = image.stock(va, 4)
        assert image.pe(0, va, 4) == image.pe(1, va, 4) == stock, (address(va), tag)
        word = int.from_bytes(stock, 'little')
        args = ', '.join(['@$tid', *(v for _, _, v, _ in fields)])
        fmt = ' '.join(f'{name}={kind}' for name, kind, _, _ in fields)
        emit = f'.printf \\"R25W pkg=v3 site={va:08X} tag=r37d2_{tag} tid=%x {fmt}\\\\n\\", {args}'
        conditions = [guard for _, _, _, guard in fields if guard]
        if conditions:
            emit = (f'.if ({" and ".join(conditions)}) {{ {emit} }} .else {{ '
                    f'.printf \\"R25W pkg=v3 site={va:08X} tag=r37d2_{tag} tid=%x unreadable=1\\\\n\\", @$tid }}')
        yield (f'.if (dwo({pc}) = 0x{word:08x}) {{ bp{number} {pc} "{emit}; bc {number}; gc" }} '
               f'.else {{ .echo R37_D2_WITNESS_NOT_ARMED site={va:08X} tag={tag} }}')


def main(target):
    census = target/'census'
    work = target/'wk-r37-d2'
    all_rows = load_tsv(census/'r24-gates-master.tsv')
    rows = [r for r in all_rows if r['pkg'] == 'v3' and r['root'].split()[-1] in ROOTS and r['fix_status'] == 'open']
    assert Counter(r['root'].split()[-1] for r in rows) == COUNTS
    assert len({r['site_elf'] for r in rows}) == len(rows)
    ida = json.loads((work/'ida-walk.json').read_text(encoding='utf-8'))
    values = load_tsv(census/'r25-witness-values-r34-witness-b.tsv')
    at_site = defaultdict(list)
    for number, witness in enumerate(values, 2):
        at_site[witness['site_elf']].append(f'{number}:{witness["pkg"]}/{witness["tag"]}/{witness["status"]}')
    evidence = []
    with ExitStack() as stack:
        image = Images(stack, target)
        assert image.hook(0x0196D630, b'\x0f\x0b') and image.hook(0x00022DF0)
        flow = Flow(ida['blocks']['064149E0'], image)
        for row in rows:
            original = row.copy()
            stage = row['root'].split()[-1]
            site, func = (int(row[k].split()[0], 16) for k in ('site_elf', 'function'))
            sink = int(row['note'].split('sink ')[1].split()[0], 16)
            ins = image.ins(site, count=1)[0]
            actual = relative_target(ins)
            old, patched = (image.pe(i, site, ins.size) for i in range(2))
            assert ins.bytes == old, (row['site_elf'], 'unexpected baseline PE vs ELF')
            chains = ida[stage][address(func)]
            assert chains[0] is not None, (stage, row['function'])
            if stage == ROOTS[0]:
                assert chains[0][0] == '03C5E130@03C5E18D>021D14A0' and chains[1] is None
            ctx = ida['instructions'][address(site)]
            block, gate = flow.gates_at(site) if func == 0x064149E0 else ('', [])
            status, kind, owner, note = judge(row, site, func, sink, actual, ctx, block, gate, image)
            row.update(fix_status=status, kind=kind, owner=owner, note=note)
            same = ', '.join(at_site[row['site_elf']]) or 'none'
            row['stock_evidence'] += f'; r34-b same PC evidence (not caller-qualified): {same}'
            evidence.append(dict(site_elf=address(site), sink=address(sink), instruction=describe(ins), elf=ins.bytes.hex(),
                                 stock_pe=old.hex(), r21_attach=patched.hex(), sink_entry_r21=image.pe(1, sink, 8).hex(),
                                 direct_chain=' '.join(chains[0]), block=block, branches=' / '.join(gate),
                                 source=original['history'], r34_site_only=same))
        names = [dict(va=address(va), name=name, kind='function' if va in (0x03C5E130,0x03C5E1B0,0x03C589F0,0x06414960,0x064149E0) else 'site', expected_bytes=image.ins(va, count=1)[0].bytes.hex(), comment=comment) for va,(name,comment) in NAMES.items()]
        probe_lines = list(cold_witnesses(image))
    save_tsv(census/'r37-gates-d2.tsv', rows, FIELDS)
    (census/'r37-d2-witness.cdb').write_text('\n'.join(probe_lines)+'\n', encoding='ascii', newline='\n')
    save_tsv(work/'site-evidence.tsv', evidence, list(evidence[0]))
    (target/'ida-queue-r37-d2.json').write_text(json.dumps(names, indent=2)+'\n', encoding='utf-8')
    print(dict(Counter((r['root'].split()[-1], r['fix_status']) for r in rows)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('target', type=Path)
    main(parser.parse_args().target)
