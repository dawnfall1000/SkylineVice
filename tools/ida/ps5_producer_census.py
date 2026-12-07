"""Read-only PS5 retail startup census. Run on a disposable, named IDB copy only.

idat -A -L<census.log> -S"<this.py> <repo> <output-dir> [depth] [root,...|probe]" <retail-ro.i64>
Root selectors are the keys in ROOTS (or an ELF VA prefixed with 0x). 'probe'
checks the database, sink discovery and decoder plumbing without walking roots.
Join its raw output with census_join.py --walker-input SHARD=<output-dir>.
Paths in the IDA -S argument must be quoted individually if they contain
spaces. Nothing is written to the IDB.
"""
import collections
import csv
import functools
import hashlib
import json
from pathlib import Path
import re
import struct
import traceback

import ida_auto
import ida_bytes as B
import ida_fixup
import ida_funcs as F
import ida_gdl
import ida_idp
import ida_loader
import ida_name
import ida_nalt
import ida_pro
import ida_segment
import ida_ua as U
import ida_xref as X
import idautils
import idc

ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
ROOTS = {
    '180': [0x064E8D00], '181': [0x069A1160], '182': [0x07D99180],
    '183': [0x0449DA40], '184': [0x01914620], '186': [0x05EA1C00],
    '188': [0x081E76D0], '189': [0x081E7720], '252': [0x0449D8C0, 0x0472CCC0],
    'post-group': [0x0449C70B, 0x0183A540, 0x04498740, 0x04498840, 0x01848C70,
                   0x08C01D50, 0x0449BC20, 0x0449BF50, 0x0449A460],
    'menu-ui': [0x0113D118, 0x018E4600, 0x01A1FFA0, 0x01A22D20, 0x01A1AFD0,
                0x02638450, 0x01C8EA40, 0x08CF3FF0, 0x01A1E599],
}
POOLS = {0x0E3BEC80: 'raw-view descriptors', 0x0E3BEC30: 'texture-alias pool',
         0x0E3BEF00: 'completion pool', 0x0E7BBC58: 'descriptor table',
         0x0E3D1F08: 'deferred view list', 0x0E3D1F10: 'deferred view list',
         0x0E3D1F18: 'deferred view list'}
SEEDS = {0x0386A690: 'keyed target', 0x0386BC10: 'buffer + view',
         0x025D58D0: 'typed buffer', 0x0135DB40: 'raw buffer view',
         0x014CCAA0: 'secondary buffer view', 0x014C9990: 'structured buffer',
         0x01BC9780: 'texture view', 0x01BCBCD0: 'texture backing',
         0x01BC6540: 'texture root', 0x0386A650: 'keyed target wrapper',
         0x02C16D50: 'vertex/index upload', 0x02C1F370: 'CPU-initialized backing',
         0x08516FE0: 'color-target view', 0x02F38DC0: 'named registry shell',
         0x040D4180: 'seed 040D4180', 0x0852FE10: 'seed 0852FE10',
         0x014CA5DB: 'descriptor assertion', 0x0135E49C: 'raw-view assertion'}
UPDATE1 = (0x0555E500, 0x008DFDC0, 0x020D7F40, 0x069AE840, 0x007297D0,
           0x00793AA0, 0x00793750, 0x067544C0, 0x06F60000)
UPDATE2 = (0x01AA30D0, 0x00792B20, 0x00792C70, 0x069A1170, 0x06382680,
           0x0148E1A0, 0x055BECA0, 0x007941A0, 0x00797520, 0x00E8FE70,
           0x011D7B10, 0x0124D0C0, 0x00793950, 0x007928B0, 0x00792DC0,
           0x017B4BB0, 0x06382930, 0x044DAE50, 0x053E0CA0)
LIB = re.compile(r'^lib(?:Sce(?:Agc|VideoOut|Ampr|Gnm|Gpu|Graphics)|kernel.*(?:Ampr|Gpu))', re.I)
# An instruction must start at a code head; the byte search is just a fast prefilter.
BRANCH = re.compile(rb'[\xe8\xe9\xeb\xff]|[\x40-\x4f\x2e\x3e\x66\x67\xf2\xf3\x64\x65](?=[\xe8\xe9\xeb\xff])')
FF = re.compile(rb'\xff([\x10-\x2f\x50-\x6f\x90-\xaf\xd0-\xef])')
SCRIPT = Path(__file__).resolve()


def hx(a):
    return f'{a:08X}'


def load_elf(path):
    data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != ELF_SHA:
        raise ValueError('not the pinned PS5 retail ELF')
    phoff, shoff = struct.unpack_from('<QQ', data, 32)
    phsz, nph, shsz, nsh, shstr = struct.unpack_from('<HHHHH', data, 54)
    segments, reloc = [], {}
    for i in range(nph):
        kind, flags, offset, va, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff+i*phsz)
        if kind == 1:
            segments.append((va, va+size, offset, flags))
    for i in range(nsh):
        _, kind, _, _, off, size, _, _, _, entsz = struct.unpack_from('<II4QII2Q', data, shoff+i*shsz)
        if kind == 4 and entsz == 24:
            for site, info, addend in struct.iter_unpack('<QQq', memoryview(data)[off:off+size]):
                if info == 8:  # R_X86_64_RELATIVE, no symbol
                    reloc[site] = addend
    # PS5 stripped files may omit section headers. The SCE RELA tables are
    # addressed by offsets into PT_SCE_DYNLIBDATA, not by ELF image VA.
    dyn = sce = None
    for i in range(nph):
        kind, _, off, _, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff+i*phsz)
        if kind == 2:
            dyn = (off, size)
        if kind == 0x61000000:
            sce = (off, size)
    if dyn:
        off, size = dyn
        tags = dict(struct.iter_unpack('<QQ', memoryview(data)[off:off+size-size%16]))
        tables = []
        if 7 in tags and tags.get(9) == 24:  # DT_RELA / DT_RELASZ / DT_RELAENT
            table, size = tags[7], tags.get(8, 0)
            for lo, hi, base, _ in segments:
                if size and lo <= table and table+size <= hi:
                    tables.append((base+table-lo, size))
                    break
        if sce:
            start, size = tags.get(0x6100002F, -1), tags.get(0x61000031, 0)
            if 0 <= start <= start+size <= sce[1] and size:
                tables.append((sce[0]+start, size))
        for off, size in tables:
            if size % 24:
                raise ValueError('invalid retail RELA table size')
            for site, info, addend in struct.iter_unpack('<QQq', memoryview(data)[off:off+size]):
                if info == 8:
                    reloc[site] = addend
    return data, segments, reloc


@functools.lru_cache(maxsize=400000)
def owner(ea):
    f = F.get_func(ea)
    return f.start_ea if f else None


def is_code(ea):
    return B.is_code(B.get_flags(ea))


def decode(ea):
    ins = U.insn_t()
    return ins if U.decode_insn(ins, ea) else None


def drefs(ea):
    return idautils.DataRefsFrom(ea)


def op_text(ea, n=0):
    return idc.print_operand(ea, n)


def addr_operand(ins, n):
    op = ins.ops[n]
    if op.type == U.o_mem:
        return op.addr
    text = op_text(ins.ea, n)
    if op.type == U.o_displ and ('rip' in text.lower() or '[' not in text):
        return next(drefs(ins.ea), None)
    return None


def local_defs(ea, func, limit=28):
    """One basic-block backward slice. Do not select one arm at a merge."""
    out = []
    while len(out) < limit and ea > func and B.is_flow(B.get_flags(ea)):
        if B.has_xref(B.get_flags(ea)) and any(x != B.prev_head(ea, func) for x in idautils.CodeRefsTo(ea, False)):
            break
        ea = B.prev_head(ea, func)
        if ea == idc.BADADDR or not is_code(ea) or owner(ea) != func:
            break
        ins = decode(ea)
        if ins is None:
            break
        mnemonic = ins.get_canon_mnem()
        if mnemonic in ('call', 'jmp', 'ret', 'retn', 'int', 'ud2'):
            break
        out.append(ins)
    return out


def regtext(op):
    return ida_ua_reg(op.reg)


def ida_ua_reg(reg):
    return (ida_idp.get_reg_name(reg, 8) or '').lower()


def slot_for_operand(ea, n, ins):
    text = op_text(ea, n).lower()
    direct = addr_operand(ins, n)
    if direct is not None:
        return direct
    match = re.fullmatch(r'(?:\w+ ptr )?\[(r\w+)(?:([+-])([0-9a-f]+h?|0x[0-9a-f]+))?\]', text)
    if not match:
        return None
    r, sign, off = match.groups()
    off = int(off.rstrip('h'), 16) if off else 0
    return r, -off if sign == '-' else off


def _has_fixup(ea):
    """IDA 9.x changed get_fixup() to take a fixup_data_t out-parameter."""
    try:
        return bool(ida_fixup.contains_fixups(ea, 8))
    except Exception:
        return False


class Census:
    def __init__(self, repo, out, depth):
        self.out, self.depth = out, depth
        self.data, self.segments, self.rel = load_elf(repo/'_decomp/ps5-retail/eboot.elf')
        self.names = {int(a, 16): n for a, n in re.findall(
            r'^0x([\dA-Fa-f]+)\s+(\S+)', (repo/'IDA-Names-PS5-Retail.md').read_text(encoding='utf-8'), re.M)}
        boundary_path = repo/'target/census/boundary.tsv'
        providers = {}
        if boundary_path.is_file():
            with boundary_path.open(encoding='utf-8-sig', newline='') as stream:
                for row in csv.DictReader(stream, delimiter='\t'):
                    if row.get('nid'):
                        providers[row['nid'].split('#',1)[0]] = row
        self.registry = []
        for row in json.loads((repo/'target/ps5-boot-current/retail.registry.json').read_text()):
            provider = providers.get(row['nid'].split('#',1)[0])
            if LIB.match(row['library']) or provider:
                self.registry.append({**row, 'provider_evidence': provider})
        self.slots, self.plt, self.import_calls = {}, {}, {}
        for i, row in enumerate(self.registry):
            slot = int(row['targetOffset'], 16)
            self.slots[slot] = i
            for text in row['callSites']:
                site = int(text, 16)
                self.import_calls[site] = i
                if row['relocationType'] == 'R_X86_64_JUMP_SLOT':
                    self.plt[site] = i
        self.sinks = collections.defaultdict(list)
        self.graph, self.indirect = {}, {}
        self.resolved, self.stats = {}, {}
        self.registration = {}
        self.proxies = {}
        self.missing_direct = set()

    @functools.lru_cache(maxsize=200000)
    def label(self, ea):
        name = ida_name.get_ea_name(ea)
        return (name if name and not name.startswith(('sub_', 'loc_', 'unk_')) else None) or self.names.get(ea) or name or hx(ea)

    def stock(self, ea, n):
        for lo, hi, base, _ in self.segments:
            if lo <= ea and ea+n <= hi:
                return self.data[base+ea-lo:base+ea-lo+n]
        return b''

    def ptr(self, slot):
        if slot in self.rel:
            return self.rel[slot], 'ELF relative relocation'
        if slot in self.slots:
            return None, ''
        data = self.stock(slot, 8)
        if len(data) == 8:
            val = int.from_bytes(data, 'little')
            if val and is_code(val):
                return val, 'ELF pointer table'
        if ida_fixup.exists_fixup(slot):  # IDA 9.x: get_fixup(fd, source) fills a fixup_data_t
            val = B.get_qword(slot)
            if val and is_code(val):
                return val, 'IDA fixup'
        return None, ''

    def trace(self, op, ins, defs, level=0):
        """Recover static register/address values and one proven constructor vptr."""
        if level > 6:
            return None, ''
        if op.type in (U.o_imm, U.o_near):
            return (op.value if op.type == U.o_imm else op.addr), 'immediate'
        if op.type == U.o_reg:
            return self.reg_value(regtext(op), defs, level+1)
        slot = slot_for_operand(ins.ea, op.n, ins)
        if isinstance(slot, tuple):
            base, disp = slot
            val, why = self.reg_value(base, defs, level+1)
            if val is not None:
                if ins.get_canon_mnem() == 'lea':
                    return val+disp, why
                return self.ptr(val+disp)
            # Same-block, register-identical construction: mov [obj], vptr.
            if disp == 0:
                for i, prev in enumerate(defs):
                    if prev.get_canon_mnem() == 'mov' and slot_for_operand(prev.ea, 0, prev) == (base, 0):
                        vptr, evidence = self.trace(prev.ops[1], prev, defs[i+1:], level+1)
                        if vptr is not None:
                            return vptr, 'same-block vptr store; '+evidence
                        break
                    if prev.ops[0].type == U.o_reg and regtext(prev.ops[0]) == base:
                        break
        elif isinstance(slot, int):
            if ins.get_canon_mnem() == 'lea':
                return slot, 'RIP address'
            return self.ptr(slot)
        return None, ''

    def reg_value(self, reg, defs, level):
        if level > 6:
            return None, ''
        for i, prev in enumerate(defs):
            d = prev.ops[0]
            if d.type != U.o_reg or regtext(d) != reg:
                continue
            mn = prev.get_canon_mnem()
            if mn in ('test', 'cmp', 'push', 'bt', 'nop'):
                continue
            if mn == 'xor' and prev.ops[1].type == U.o_reg and prev.ops[1].reg == d.reg:
                return 0, 'zeroing xor'
            if mn in ('mov', 'lea', 'movzx', 'movsxd'):
                return self.trace(prev.ops[1], prev, defs[i+1:], level+1)
            break
        return None, ''

    def registered(self):
        # Recover exact address-taken init callbacks passed as SysV RDI
        # to Register(init_fn, hash, flags), not every address-taken function.
        targets = set()
        for site in idautils.CodeRefsTo(0x037D2CA0, False):
            f = owner(site)
            if f is None:
                continue
            val, why = self.reg_value('rdi', local_defs(site, f), 0)
            if val is not None and owner(val) == val:
                targets.add(val)
        if targets:
            for site in (0x08C01F97,):
                self.registration[site] = (tuple(sorted(targets)), 'registered init table; mode mask not filtered; partial')
        for sites, targets in [((0x01848F82, 0x01848FA5), UPDATE1), ((0x01849084, 0x018490A7), UPDATE2)]:
            for site in sites:
                ins = decode(site)
                if ins and ins.get_canon_mnem() == 'call':
                    self.registration[site] = (tuple(x for x in targets if owner(x) == x),
                                               'post-group registered update list; partial virtual alternatives')
        # These are data-registration edges, not control-transfer instructions.
        self.proxies[0x0449D8C0] = [(0x0449D8F5, 0x0472CCC0, 'registered asynchronous job')]
        self.proxies[0x0183A540] = [(0x0183A540, 0x04498740, 'known concrete lifecycle handler')]
        self.proxies[0x018E4600] = [(0x018E4698, 0x051E23C0, 'ordered Scaleform record; other classes unresolved')]
        # Also traverse update registrations even if IDA represents the first
        # call as a vtable dispatcher rather than the direct +18 record call.
        self.proxies[0x01848C70] = [(0x01848F82, x, 'registered update key 1') for x in UPDATE1]
        self.proxies[0x01848C70] += [(0x01849084, x, 'registered update key 2') for x in UPDATE2]

    def discover(self):
        for ea, kind in SEEDS.items():
            f = owner(ea)
            if f is not None:
                self.sinks[f].append(['seed', ea, kind])
        for cell, kind in POOLS.items():
            for site in idautils.DataRefsTo(cell):
                f = owner(site)
                if f is not None and is_code(site):
                    self.sinks[f].append(['pool', site, f'{kind} {hx(cell)}'])
        for site, idx in self.import_calls.items():
            if site in self.plt:
                for caller in idautils.CodeRefsTo(site, False):
                    f = owner(caller)
                    if f is not None:
                        self.sinks[f].append(['import', caller, idx])
            else:
                f = owner(site)
                if f is not None:
                    self.sinks[f].append(['import', site, idx])
        for f, evidence in self.sinks.items():
            if not any(x[0] == 'pool' for x in evidence):
                continue
            for lo, hi in idautils.Chunks(f):
                raw = self.stock(lo, hi-lo)
                for match in re.finditer(rb'\xcd\x41', raw):
                    site = lo+match.start()
                    if is_code(site):
                        evidence.append(['int41-in-pool-referencing-function', site, 'association; guard predicate not proven'])

    def ranges(self, f, entry):
        if entry == f:
            # Include IDA out-of-line chunks. This is a conservative may-walk.
            return tuple(idautils.Chunks(f))
        flow = list(ida_gdl.FlowChart(F.get_func(f), flags=ida_gdl.FC_NOEXT))
        block = next((b for b in flow if b.start_ea <= entry < b.end_ea), None)
        if block is None:
            raise ValueError(f'no CFG block for interior root {hx(entry)}')
        pending, seen, out = [block], set(), []
        while pending:
            b = pending.pop()
            if b.id in seen:
                continue
            seen.add(b.id)
            out.append((entry if b.id == block.id else b.start_ea, b.end_ea))
            pending.extend(b.succs())
        return sorted(out)

    def edges(self, f, entry):
        key = (f, entry)
        if key in self.graph:
            return self.graph[key]
        edges, indirect = list(self.proxies.get(f, ())), []
        for lo, hi in self.ranges(f, entry):
            raw = self.stock(lo, hi-lo)
            for match in BRANCH.finditer(raw):
                i = match.start()
                site = lo+i
                if raw[i] == 0xff and (i+1 == len(raw) or not FF.match(raw, i)):
                    continue
                if not is_code(site):
                    continue
                ins = decode(site)
                if not ins or ins.get_canon_mnem() not in ('jmp', 'call'):
                    continue
                op = ins.ops[0]
                if op.type in (U.o_near, U.o_far):
                    val = op.addr
                    nextf = owner(val)
                    if nextf is not None and (nextf != f or val == f and ins.get_canon_mnem() == 'call'):
                        edges.append((site, nextf, 'direct '+ins.get_canon_mnem()))
                    elif nextf is None and val not in self.plt:
                        self.missing_direct.add((site, val))
                    continue
                # The IDA switch description is an intraprocedural control
                # transfer, not a call. Keep switches that can leave this body.
                sw = ida_nalt.get_switch_info(site) if ins.get_canon_mnem() == 'jmp' else None
                if sw is not None:
                    refs = tuple(idautils.CodeRefsFrom(site, False))
                    if refs:
                        for val in refs:
                            nextf = owner(val)
                            if nextf is not None and nextf != f:
                                edges.append((site, nextf, 'IDA switch tail'))
                        continue
                text = op_text(site)
                indirect.append(site)
                if site in self.import_calls or addr_operand(ins, 0) in self.slots:
                    self.resolved[site] = ((), 'exact console import relocation')
                    continue
                if site in self.registration:
                    targets, why = self.registration[site]
                    edges.extend((site, target, why) for target in targets)
                    self.resolved[site] = (targets, why)
                else:
                    targets = tuple(sorted({owner(x) for x in idautils.CodeRefsFrom(site, False) if owner(x) is not None}))
                    if targets:
                        self.resolved[site] = (targets, 'IDA annotated indirect xref')
                        edges.extend((site, x, 'IDA annotated indirect xref') for x in targets if x != f)
                        continue
                    val, why = self.trace(op, ins, local_defs(site, f))
                    if val is not None and owner(val) is not None:
                        target = owner(val)
                        self.resolved[site] = ((target,), why)
                        if target != f:
                            edges.append((site, target, why))
                        continue
                self.indirect[site] = (f, text, self.cdb(site, ins, text))
        result = sorted(set(edges)), indirect
        self.graph[key] = result
        return result

    def cdb(self, site, ins, text):
        # MASM treats bare register tokens differently from symbols; retain the
        # entire effective address for indexed memory operands.
        expr = text.lower()
        match = re.search(r'\[([^]]+)\]', expr)
        if ins.ops[0].type == U.o_reg:
            expr = '@'+regtext(ins.ops[0])
        elif match:
            expr = re.sub(r'\b([0-9][0-9a-f]*|[a-f][0-9a-f]*)h\b', r'0x\1', match.group(1))
            expr = re.sub(r'\b(r(?:1[0-5]|[8-9]|[abcd]x|[sb]p|[sd]i|ip))\b', r'@\1', expr)
            expr = re.sub(r'(?<![\w])([0-9]+)(?![\w])', r'0x\1', expr)
            expr = 'poi('+expr.replace('@rip', f'(@rip+0x{ins.size:X})')+')'
        elif (cell := addr_operand(ins, 0)) is not None:
            expr = f'poi(retail+0x{cell+0x10000:X})'
        else:
            # One-step fallback prints RIP after the actual transfer. Do not
            # auto-continue: this is explicitly an interactive fallback.
            return f'bu retail+0x{site+0x10000:X} "u @rip L1; t; r rip"'
        return f'bu /1 retail+0x{site+0x10000:X} ".echo CENSUS_{hx(site)}_TARGET; ? {expr}; gc"'

    def walks(self, root_map):
        reachable = collections.defaultdict(list)
        sites = collections.defaultdict(list)
        paths = {}
        for root, entries in root_map.items():
            for entry in entries:
                f = owner(entry)
                if f is None:
                    raise ValueError(f'unanalyzed root {root} {hx(entry)}')
                if not is_code(entry):
                    raise ValueError(f'root is not an original code head: {root} {hx(entry)}')
                key = (f, entry)
                q = collections.deque([(key, 0)])
                parents, checked, cut, cycles = {key: None}, set(), set(), 0
                while q:
                    node, depth = q.popleft()
                    edges, more = self.edges(*node)
                    checked.update(more)
                    for site, target, why in edges:
                        dst = (target, target)
                        if dst in parents:
                            cycles += 1
                            continue
                        if depth >= self.depth:
                            cut.add(target)
                            continue
                        parents[dst] = (node, site, why)
                        q.append((dst, depth+1))
                info = (root, entry)
                paths[info] = parents
                for node in parents:
                    reachable[node].append(info)
                for site in checked:
                    sites[site].append(info)
                self.stats[f'{root}:{hx(entry)}'] = dict(functions=len({n[0] for n in parents}),
                    indirect=len(checked), resolved=sum(x in self.resolved and x not in self.indirect for x in checked),
                    unresolved=sum(x in self.indirect for x in checked), repeat_edges=cycles,
                    depth_cut=len(cut.difference(n[0] for n in parents)))
                print(f'census root {root}:{hx(entry)} {self.stats[f"{root}:{hx(entry)}"]}', flush=True)
        return reachable, sites, paths

    def reader_kind(self, site, func):
        name = (self.label(site)+' '+self.label(func)).lower()
        if any(s in name for s in ('retire', 'release', 'destroy', 'shutdown')):
            return 'retirement/name'
        if 'nonempty' in name:
            return 'nonempty/name; predicate not proved'
        if 'emptyframe' in name or 'empty_frame' in name:
            return 'empty-frame/name; predicate not proved'
        return 'gate unknown'

    @functools.lru_cache(maxsize=20000)
    def readers(self, cell):
        rows = []
        for ea in idautils.DataRefsTo(cell):
            if not is_code(ea) or (f := owner(ea)) is None:
                continue
            ins = decode(ea)
            if ins is None or ins.get_canon_mnem() == 'lea':
                continue
            feat = ins.get_canon_feature()
            matches = [op.n for op in ins.ops if op.type != U.o_void and addr_operand(ins, op.n) == cell]
            if not matches or not any(feat & (0x100 << n) for n in matches):  # CF_USE1..n
                continue
            rows.append([hx(ea), self.label(f), self.reader_kind(ea, f), 'RIP/data reference'])
            if ins.get_canon_mnem() != 'mov' or ins.ops[0].type != U.o_reg:
                continue
            r = regtext(ins.ops[0])
            k = ea
            for _ in range(10):
                k = B.next_head(k, F.get_func(f).end_ea)
                if k == idc.BADADDR or not is_code(k) or not B.is_flow(B.get_flags(k)) or B.has_xref(B.get_flags(k)):
                    break
                follow = decode(k)
                if follow is None or follow.get_canon_mnem() in ('call', 'jmp', 'ret', 'retn'):
                    break
                feat = follow.get_canon_feature()
                for op in follow.ops:
                    if op.type in (U.o_displ, U.o_phrase) and feat & (0x100 << op.n):
                        addr = slot_for_operand(k, op.n, follow)
                        if isinstance(addr, tuple) and addr[0] == r:
                            rows.append([hx(k), self.label(f), self.reader_kind(k, f), 'field '+op_text(k, op.n)])
                if follow.ops[0].type == U.o_reg and regtext(follow.ops[0]) == r and feat & 4:
                    break
        return rows

    def publications(self, site, func):
        # Stock return RAX, same function; retain only the exact global store,
        # and distinguish unproven object-field aliases by function scope.
        tracked = {'rax'}
        k, cells, fields = site, [], []
        for _ in range(15):
            chunk = F.get_fchunk(k)
            k = B.next_head(k, chunk.end_ea if chunk else k+1)
            if k == idc.BADADDR or not is_code(k) or owner(k) != func or not B.is_flow(B.get_flags(k)):
                break
            if any(True for _ in idautils.CodeRefsTo(k, False)):
                break
            ins = decode(k)
            if not ins:
                break
            mn = ins.get_canon_mnem()
            if mn in ('call', 'jmp', 'ret', 'retn', 'int', 'ud2'):
                break
            d, s = ins.ops[0], ins.ops[1]
            copied = mn == 'mov' and s.type == U.o_reg and regtext(s) in tracked
            if copied and d.type in (U.o_mem, U.o_displ, U.o_phrase):
                if (cell := addr_operand(ins, 0)) is not None and not is_code(cell):
                    cells.append(cell)
                else:
                    fields.append(f'{hx(k)}:{op_text(k)}')
            if d.type == U.o_reg and ins.get_canon_feature() & 4:  # CF_CHG1
                dest = regtext(d)
                if copied:
                    tracked.add(dest)
                else:
                    tracked.discard(dest)
            if not tracked:
                break
        return sorted(set(cells)), fields

    def path(self, parents, node):
        path = []
        while (item := parents[node]) is not None:
            prev, site, why = item
            path.append([hx(site), hx(node[0]), self.label(node[0]), why])
            node = prev
        return list(reversed(path))

    def propagate_imports(self):
        # Reverse dataflow over the bounded walked graph, including recovered
        # indirect edges. First-discovery time is not used as a path predicate.
        incoming = collections.defaultdict(set)
        for (f, _), (edges, _) in self.graph.items():
            for _, target, _ in edges:
                incoming[target].add(f)
        proof = collections.defaultdict(dict)
        for f, evidence in self.sinks.items():
            for kind, _, item in evidence:
                if kind == 'import':
                    proof[f][item] = 0
        for i in range(len(self.registry)):
            starts = [f for f, e in self.sinks.items() if any(k == 'import' and n == i for k, _, n in e)]
            q = collections.deque(starts)
            while q:
                f = q.popleft()
                depth = proof[f][i]+1
                if depth > self.depth:
                    continue
                for p in incoming[f]:
                    if i not in proof[p]:
                        proof[p][i] = depth
                        q.append(p)
        return proof

    def run(self, root_map):
        self.discover()
        self.registered()
        print(f'census sinks: {len(self.sinks)}; selected title imports: {len(self.registry)}; registered dispatch sites: {[(hx(k), len(v[0])) for k,v in self.registration.items()]}', flush=True)
        reached, indirect, paths = self.walks(root_map)
        imports = self.propagate_imports()
        producers = {}
        for node, roots in reached.items():
            f, entry = node
            edges, _ = self.graph[node]
            candidates = []
            for site, target, why in edges:
                if target not in self.sinks:
                    continue
                if f in self.sinks and not any(k == 'import' for k, _, _ in self.sinks[target]):
                    # No duplicate primitive -> nested legacy primitive rows.
                    continue
                candidates.append((site, target, self.sinks[target], 'call into boundary'))
            for kind, site, data in self.sinks.get(f, ()):
                if entry != f and not any(lo <= site < hi for lo, hi in self.ranges(f, entry)):
                    continue
                if kind == 'import':
                    # Keep raw boundary calls independently visible. Do not
                    # mislabel them as the outer engine replacement boundary.
                    candidates.append((site, f, [[kind, site, data]], 'raw console call; review outer cut'))
                elif kind == 'pool':
                    candidates.append((site, f, [[kind, site, data]], 'inline pool use; review operation'))
            for site, target, evidence, cut in candidates:
                if not is_code(site):
                    continue
                key = (site, target)
                if key not in producers:
                    ins = decode(site)
                    if ins is None:
                        continue
                    regs = {}
                    if cut.startswith('call'):
                        defs = local_defs(site, f)
                        for reg in ('rdi', 'rsi', 'rdx', 'rcx', 'r8', 'r9'):
                            val, why = self.reg_value(reg, defs, 0)
                            if val is not None:
                                regs[reg] = [f'0x{val:X}', why]
                    cells, fields = self.publications(site, f) if ins.get_canon_mnem() == 'call' else ([], [])
                    # Only exact import matches at the raw boundary. For
                    # engine calls, use the downstream may-reach import set.
                    ids = (sorted({i for k, _, i in evidence if k == 'import'}) if cut.startswith('raw') else
                           sorted(imports.get(target, {})) if cut.startswith('call') else [])
                    producers[key] = dict(site=hx(site), stock_bytes=self.stock(site, ins.size).hex(),
                        function=hx(f), function_name=self.label(f), site_name=self.label(site),
                        sink=hx(target), sink_name=self.label(target), site_kind=cut,
                        boundary=evidence, import_ids=ids, args=regs, cells=[hx(x) for x in cells],
                        fields=fields, readers={hx(x): self.readers(x) for x in cells},
                        paths={}, coverage='static may-reach')
                p = producers[key]
                for info in roots:
                    rk = f'{info[0]}:{hx(info[1])}'
                    path = self.path(paths[info], node)
                    if rk not in p['paths'] or len(path) < len(p['paths'][rk]):
                        p['paths'][rk] = path
        self.out.mkdir(parents=True, exist_ok=True)
        def save(name, value):
            (self.out/name).write_text(json.dumps(value, separators=(',', ':'), ensure_ascii=False)+'\n', encoding='utf-8')
        save('static_producers.json', sorted(producers.values(), key=lambda p: (p['site'], p['sink'])))
        save('static_indirect.json', [dict(site=hx(ea), function=hx(self.indirect[ea][0]),
             function_name=self.label(self.indirect[ea][0]), receiver=self.indirect[ea][1],
             cdb=self.indirect[ea][2], roots=[f'{r}:{hx(e)}' for r, e in indirect[ea]],
             partial=self.resolved.get(ea)) for ea in sorted(self.indirect)])
        save('static_boundary.json', dict(registry=self.registry, sinks={hx(f): [self.label(f), e] for f,e in self.sinks.items()},
             resolved_indirect={hx(ea): [list(map(hx, targets)), why] for ea, (targets, why) in self.resolved.items()},
             direct_target_gaps=sorted([[hx(a), hx(b)] for a,b in self.missing_direct]),
             root_stats=self.stats, depth=self.depth, relative_relocations=len(self.rel),
             functions=len({n[0] for n in reached}), import_backward_max_depth=max((max(d.values()) for d in imports.values()), default=0),
             import_backward_functions=len(imports), elf_sha=ELF_SHA))
        print(f'CENSUS COMPLETE: {len(producers)} cut/operation rows; {len(self.indirect)} unresolved sites', flush=True)


def main():
    if list(idc.ARGV[1:]) == []:
        raise ValueError(__doc__)
    if Path(ida_loader.get_path(ida_loader.PATH_TYPE_IDB)).stem != 'retail-ro':
        raise SystemExit('Refusing to touch any IDB other than the disposable retail-ro copy')
    ida_loader.set_database_flag(ida_loader.DBFL_KILL)
    repo, out, *options = idc.ARGV[1:]
    try:
        ida_auto.enable_auto(False)
        depth = int(options[0]) if options else 40
        selection = options[1] if len(options) >= 2 else ''
        if not 0 <= depth <= 80 or len(options) > 2:
            raise ValueError('depth must be in [0,80]')
        census = Census(Path(repo), Path(out), depth)
        if selection == 'probe':
            census.discover()
            census.registered()
            fn = owner(0x0135DB40)
            assert fn == 0x0135DB40 and census.stock(0x0135E49C, 2) == b'\xcd\x41'
            edges, indirect = census.edges(fn, fn)
            assert edges and len(census.sinks) > 16 and census.registry and census.names
            census.out.mkdir(parents=True, exist_ok=True)
            (census.out/'walker-probe.json').write_text(json.dumps(dict(sinks=len(census.sinks),
                registry=len(census.registry), relative_relocations=len(census.rel), names=len(census.names),
                primitive_edges=len(edges), primitive_indirect=len(indirect), probe_name=census.label(fn),
                registered={hx(k):len(v[0]) for k,v in census.registration.items()}), indent=2)+'\n')
        else:
            roots = ({r: ([int(r, 16)] if r.startswith('0x') else ROOTS[r])
                      for r in selection.split(',')} if selection else ROOTS)
            census.run(roots)
    except BaseException:
        Path(out).mkdir(parents=True, exist_ok=True)
        (Path(out)/'static_failure.txt').write_text(traceback.format_exc(), encoding='utf-8')
        traceback.print_exc()
    finally:
        ida_pro.qexit(0)


if __name__ == '__main__':
    main()
