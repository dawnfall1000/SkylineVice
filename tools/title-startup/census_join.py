"""Join PS5 retail census shards; generate a byte-gated CDB witness (does not boot).

Usage: py -3.12 tools/title-startup/census_join.py [--census-dir DIR] [--strict]
Requires Capstone for inspecting the installed x64 detours and witness sites.
The current arena installer runs in memory against the untouched baseline.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
import csv
import hashlib
import io
import json
from pathlib import Path
import re
import struct
import sys

import capstone as cs
import capstone.x86_const as x86

REPO = Path(__file__).resolve().parents[2]
BIAS = 0x10000
ORDER = ('row180', 'row181', 'rows182-188', 'row189', 'row252', 'postgroup',
         'skeleton', 'update', 'frame', 'menuui', 'audio', 'boundary')
FIELDS = ('shard root path producer_va stock_bytes sink agc_import anyps5 kyty '
          'kind format dims owner_cell readers reader_gating coverage observed nearest_module notes').split()
INDIRECT = 'site function root receiver_expr cdb_log_command'.split()
FRONTIER = {'native', 'guarded', 'uncovered'}
NA = {'', '-', '—', '–', '?', 'n/a', 'none', 'unknown', 'unresolved', 'not applicable', 'not-applicable'}
VA_RE = re.compile(r'(?<![\da-z])(?:0x)?([\da-f]{5,8})(?![\da-z])', re.I)
NID_RE = re.compile(r'(?<![\w+\-])([\w+\-]{11})(?=(?:#[\w+\-]+){0,2}(?![\w+\-]))', re.ASCII)


def va(text):
    if m := VA_RE.match(text.strip().removeprefix('ELF ').removeprefix('VA ')):
        return int(m[1], 16)
    raise ValueError(f'not an ELF VA: {text!r}')


def hx(value):
    return f'{value:08X}'


def atoms(text):
    return [s.strip() for s in re.split(r'\s+\|\s+', text or '') if s.strip().lower() not in NA]


def union(*items):
    return ' | '.join(dict.fromkeys(x for value in items for x in atoms(value)))


def norm_key(s):
    return re.sub(r'[^a-z0-9]', '', s.lower())


def read_tsv(path, warnings, required=()):
    if not path.is_file():
        return None
    reader = csv.DictReader(io.StringIO(path.read_text(encoding='utf-8-sig')), delimiter='\t')
    if reader.fieldnames is None:
        warnings.append(f'{path.name}: empty file; expected header')
        return None
    lookup = {norm_key(k): k for k in reader.fieldnames}
    if missing := [key for key in required if norm_key(key) not in lookup]:
        warnings.append(f'{path.name}: missing columns {", ".join(missing)}')
        return None
    output = []
    for number, row in enumerate(reader, 2):
        if None in row or any(v is None for v in row.values()):
            warnings.append(f'{path.name}:{number}: wrong number of TSV fields; skipped')
            continue
        normalized = {norm_key(k): v.strip() for k, v in row.items()}
        output.append((number, normalized))
    return output


def atomic_text(path, text):
    tmp = path.with_suffix(path.suffix+'.tmp')
    tmp.write_text(text, encoding='utf-8', newline='')
    tmp.replace(path)


def tsv_text(fields, rows):
    s = io.StringIO(newline='')
    w = csv.DictWriter(s, fields, delimiter='\t', lineterminator='\n', extrasaction='ignore')
    w.writeheader()
    w.writerows(rows)
    return s.getvalue()


class Pe:
    def __init__(self, data):
        self.data = data
        pe = struct.unpack_from('<I', data, 0x3c)[0]
        if data[pe:pe+4] != b'PE\0\0' or struct.unpack_from('<H', data, pe+24)[0] != 0x20b:
            raise ValueError('expected PE32+ image')
        n = struct.unpack_from('<H', data, pe+6)[0]
        opt_size = struct.unpack_from('<H', data, pe+20)[0]
        self.opt = pe+24
        start = self.opt+opt_size
        self.sections = []
        for i in range(n):
            name, vsz, rva, rawsz, raw, _, _, _, _, flags = struct.unpack_from('<8s6I2HI', data, start+i*40)
            self.sections.append((name.rstrip(b'\0'), rva, rawsz, raw, flags, vsz))
        self.imports = self.read_imports()

    def offset(self, rva, size=1):
        for _, base, length, off, _, _ in self.sections:
            if base <= rva and rva+size <= base+length:
                return off+rva-base
        return None

    def rva(self, at, size=1, executable_only=False):
        for _, base, length, off, flags, _ in self.sections:
            if off <= at and at+size <= off+length and (not executable_only or flags & 0x20000000):
                return base+at-off
        return None

    def section(self, rva):
        return next((name for name, lo, size, _, _, _ in self.sections if lo <= rva < lo+size), b'')

    def read(self, rva, size):
        at = self.offset(rva, size)
        return bytes(self.data[at:at+size]) if at is not None else b''

    def zstring(self, rva):
        at = self.offset(rva)
        if at is None:
            return ''
        end = self.data.find(b'\0', at, at+4096)
        return bytes(self.data[at:end]).decode('ascii', 'replace') if end >= 0 else ''

    def read_imports(self):
        data = self.data
        rva, size = struct.unpack_from('<II', data, self.opt+120)
        at = self.offset(rva, size) if rva else None
        result = {}
        if at is None:
            return result
        for off in range(at, at+size-19, 20):
            lookup, _, _, name, iat = struct.unpack_from('<5I', data, off)
            if not name or not iat:
                break
            lib = self.zstring(name)
            off = self.offset(lookup or iat, 8)
            if off is None:
                continue
            for i in range(16000):
                item = struct.unpack_from('<Q', data, off+8*i)[0]
                if not item:
                    break
                symbol = f'ordinal:{item & 0xffff}' if item >> 63 else self.zstring(item+2)
                result[iat+8*i] = (lib, symbol)
        return result


class TrackedImage(bytearray):
    """Record actual length-preserving writes into original executable sections."""
    def __init__(self, data, pe):
        super().__init__(data)
        self.pe = pe
        self.writes = []
        self.initial_length = len(data)

    def __setitem__(self, key, value):
        if isinstance(key, slice):
            start, end, step = key.indices(len(self))
            size = max(0, end-start)
            if step == 1 and start < self.initial_length and size:
                if len(value) != size:
                    raise ValueError('installer shifted original PE contents; need new offset mapping')
                rva = self.pe.rva(start, size, executable_only=True)
                if rva is not None and self[start:end] != value:
                    f = sys._getframe(1)
                    self.writes.append((rva, rva+size, Path(f.f_code.co_filename).name, f.f_lineno))
        elif key >= 0 and key < self.initial_length and self[key] != value:
            if (rva := self.pe.rva(key, executable_only=True)) is not None:
                f = sys._getframe(1)
                self.writes.append((rva, rva+1, Path(f.f_code.co_filename).name, f.f_lineno))
        super().__setitem__(key, value)


class Stage:
    def __init__(self, repo):
        from installers.abi.attach_ps5_arena import attach
        self.input = repo/'target/ps5-boot-current/retail.exe'
        self.old = Pe(self.input.read_bytes())
        data = TrackedImage(self.old.data, self.old)
        self.new = Pe(attach(data))
        self.patch_windows = sorted(set(data.writes))
        self.starts = sorted({w[0] for w in self.patch_windows})
        self.by_start = defaultdict(set)
        self.max_window = max((hi-lo for lo,hi,_,_ in self.patch_windows), default=0)
        for window in self.patch_windows:
            self.by_start[window[0]].add(window)
        self.md = cs.Cs(cs.CS_ARCH_X86, cs.CS_MODE_64)
        self.md.detail = True
        self.stage_sha = hashlib.sha256(self.new.data).hexdigest()
        self.old_sha = hashlib.sha256(self.old.data).hexdigest()
        self.thunks = {}

    def instruction(self, rva):
        return next(self.md.disasm(self.new.read(rva, 15), rva, 1), None)

    def windows(self, lo, hi):
        finish = bisect_right(self.starts, hi-1)
        start = bisect_right(self.starts, lo-self.max_window)
        return [w for k in self.starts[start:finish] for w in sorted(self.by_start[k]) if w[1] > lo]

    def thunk(self, start):
        if start in self.thunks:
            return self.thunks[start]
        pending, seen, bridges, traps, exits = [start], set(), set(), set(), set()
        while pending and len(seen) < 400:
            ip = pending.pop()
            if ip in seen:
                continue
            if self.new.section(ip) != b'.svtext' or abs(ip-start) > 0x1000:
                exits.add(ip)
                continue
            seen.add(ip)
            ins = self.instruction(ip)
            if ins is None:
                continue
            mn = ins.mnemonic
            if mn in ('ud2', 'int3', 'int', 'hlt'):
                traps.add(ip)
                continue
            if mn.startswith('ret'):
                continue
            op = ins.operands[0] if ins.operands else None
            if (mn == 'call' or mn.startswith('j')) and op is not None:
                if op.type == x86.X86_OP_MEM and op.mem.base == x86.X86_REG_RIP:
                    if (item := self.new.imports.get(ip+ins.size+op.mem.disp)) is not None:
                        if 'skylinevice' in item[0].lower():
                            bridges.add(item[1])
                elif op.type == x86.X86_OP_IMM:
                    if mn != 'call':
                        pending.append(op.imm)
                    elif self.new.section(op.imm) == b'.svtext' and abs(op.imm-start) < 0x1000:
                        pending.append(op.imm)
            if mn != 'jmp':
                pending.append(ip+ins.size)
        result = sorted(bridges), sorted(traps), sorted(exits), bool(pending)
        self.thunks[start] = result
        return result

    def classify(self, row, known_status):
        here = va(row['producer_va'])+BIAS
        stock = bytes.fromhex(row['stock_bytes']) if row['stock_bytes'] else b''
        n = len(stock) or 5
        before, after = self.old.read(here, n), self.new.read(here, n)
        windows = self.windows(here, here+n)
        evidence = []
        if stock and stock != before:
            evidence.append(f'baseline != ELF bytes ({before.hex() or "unmapped"} vs {stock.hex()})')
        if before == after:
            # A shard's status can refer to an ancestor or callee. Verify an
            # explicit named cut, never assume that a nearby hook covers a call.
            notes = row['notes']
            inherited = re.findall(r'(?i)\b(?:native cut|covered by|guarded by|guard cut|hook(?:ed)? at|patched at)\s*[:=]?\s*(?:ELF\s+)?(?:0x)?([0-9a-f]{5,8})\b', notes)
            for anchor in dict.fromkeys(int(a,16) for a in inherited):
                if anchor+BIAS == here or not self.by_start.get(anchor+BIAS):
                    continue
                ins = self.instruction(anchor+BIAS)
                if ins and ins.mnemonic in ('ud2','int3','int') and 'guarded' in known_status:
                    return 'guarded', evidence+[f'explicit shard guard {hx(anchor)}; installed trap verified']
                if ins and ins.mnemonic in ('jmp','call') and ins.operands and ins.operands[0].type == x86.X86_OP_IMM:
                    bridges, traps, _, bounded = self.thunk(ins.operands[0].imm)
                    if bridges and 'native' in known_status:
                        return 'native', evidence+[f'explicit shard hook {hx(anchor)}; installed bridge {", ".join(bridges)}; verify caller admission']
                    if traps and not bridges and not bounded and 'guarded' in known_status:
                        return 'guarded', evidence+[f'explicit shard hook {hx(anchor)}; staged trap path verified']
            if known_status & {'native','guarded'}:
                evidence.append('shard status not confirmed by an exact installed patch or named cut')
            return 'uncovered', evidence
        evidence.append(f'current stage {before.hex()} -> {after.hex()}')
        if windows:
            evidence.append('installer windows '+', '.join(f'{hx(lo-BIAS)}–{hx(hi-BIAS-1)} ({f}:{line})' for lo,hi,f,line in windows))
        exact = any(lo == here for lo,_,_,_ in windows)
        if windows and not exact:
            evidence.append('inside overlapping installed span; caller-specific bypass not proved')
            return 'uncovered', evidence
        ins = self.instruction(here)
        if ins is None:
            return 'uncovered', evidence
        if ins.mnemonic in ('ud2','int3','int','hlt'):
            return 'guarded', evidence+['trap at exact operation']
        if ins.mnemonic in ('jmp','call') and ins.operands:
            op = ins.operands[0]
            if op.type == x86.X86_OP_IMM:
                bridges, traps, exits, bounded = self.thunk(op.imm)
                if bridges:
                    evidence.append('installed bridge(s): '+', '.join(bridges))
                    # A reader bridge can exist solely to select a trap. Do
                    # not equate any imported bridge with a resource producer.
                    producer = any(not re.search(r'(?:_edge|_guard|_reader|_retire|_release|_shutdown)(?:_|$)', x) for x in bridges)
                    if producer and ('native' in known_status or 'guarded' not in known_status):
                        return 'native', evidence+['installed native arm; admission/runtime success not inferred']
                    if traps and ('guarded' in known_status or not producer):
                        return 'guarded', evidence+['installed trap path; no supported producer arm confirmed']
                elif traps and not bounded:
                    return 'guarded', evidence+['installed thunk has trap path; may replay stock for other callers']
            elif op.type == x86.X86_OP_MEM and op.mem.base == x86.X86_REG_RIP:
                lib, symbol = self.new.imports.get(here+ins.size+op.mem.disp, ('',''))
                if 'skylinevice' in lib.lower():
                    return 'native', evidence+[f'direct installed native import {symbol}']
        evidence.append('delta is not sufficient to classify as native or guarded')
        return 'uncovered', evidence

    def witness(self, site):
        rva = site+BIAS
        # The launcher may not have a module symbol yet. @$exentry and the
        # checked PE entry RVA give an ASLR-safe image base from the debugger.
        entry_rva = struct.unpack_from('<I', self.new.data, self.new.opt+16)[0]
        module = f'(@$exentry-0x{entry_rva:X})'
        if not any(base <= rva < base+size and flags & 0x20000000
                   for _,base,size,_,flags,_ in self.new.sections):
            return '', 'not in an executable section of the current stage'
        ins = self.instruction(rva)
        if ins is None or ins.mnemonic not in ('call', 'jmp') or not ins.operands:
            return '', 'not an indirect CALL/JMP in current stage'
        if self.old.read(rva, ins.size) != bytes(ins.bytes):
            return '', 'current installer replaced the original instruction'
        op = ins.operands[0]
        if op.type == x86.X86_OP_REG:
            target = '@'+ins.reg_name(op.reg)
            command = f'.echo CENSUS_{hx(site)}_TARGET; ? {target}; gc'
        elif op.type == x86.X86_OP_MEM and not op.mem.segment:
            mem = op.mem
            parts = []
            if mem.base == x86.X86_REG_RIP:
                parts.append(f'{module}+0x{rva+ins.size:X}')
            elif mem.base:
                parts.append('@'+ins.reg_name(mem.base))
            if mem.index:
                parts.append('@'+ins.reg_name(mem.index)+(f'*0x{mem.scale:X}' if mem.scale != 1 else ''))
            addr = '+'.join(parts)
            if mem.disp or not addr:
                mag = f'0x{abs(mem.disp):X}'
                addr += ('-' if mem.disp < 0 else '+' if addr else '')+mag
            command = (f'.echo CENSUS_{hx(site)}_TARGET; .if ($vvalid({addr},0x8)) '
                       f'{{ ? poi({addr}) }} .else {{ .echo unreadable-target-slot }}; gc')
        else:
            return '', 'cannot statically express current indirect operand in MASM'
        conditions = ' & '.join(f'(by({module}+0x{rva+i:X}) == 0x{b:02X})' for i,b in enumerate(ins.bytes))
        bp = f'bp /1 {module}+0x{rva:X} "{command}"'
        return f'.if ({conditions}) {{ {bp} }} .else {{ .echo CENSUS_{hx(site)}_STOCK_BYTES_CHANGED }}', ''


def boundary_index(rows):
    by_site = defaultdict(list)
    by_nid = defaultdict(list)
    by_name = defaultdict(list)
    callers = []
    for _, r in rows or ():
        keys = ('nid','nidfull','importnid','elnid','elfnid','encodednid','symbolnid')
        name = next((r.get(k) for k in ('importsymbol','symbol','anyps5symbol','anyps5function','providerfunction','export','name') if r.get(k)), '')
        nids = {r[k].split('#',1)[0].strip() for k in keys if r.get(k)}
        nids.update(match[1] for k in ('agcimport','import','symbolnid') for match in NID_RE.finditer(r.get(k,'')) if '#' in r.get(k,''))
        anyps5 = union(*(r.get(k,'') for k in ('anyps5','anyps5status','providerstatus','anyps5providerstatus','status')))
        kyty = union(*(r.get(k,'') for k in ('kyty','kytystatus','kytysemantic','kytysemantics','kytynote','disagreement','semanticdisagreement')))
        # The boundary sheet puts semantic disagreements after the ELF/PE
        # provenance fields in note; keep that suffix, not the boilerplate.
        text = r.get('note','')
        semantic = re.sub(r'^ELF .*?not Win32 \.idata(?:;\s*)?', '', text)
        kyty = union(kyty, semantic if semantic != text else '', r.get('kind','') if kyty else '')
        provider_fn = r.get('anyps5providerfn','')
        sites = set()
        for key in ('titleimportstubelfva','stubva','elfstubva','elfpltva','elfva','elfplt','pltva','plt','elfslotva','gotva','sinkva','sink','stub','elfstub','stubvas','elfstubvas','callsiteva','callsite','callsitevas','site','producer','producerva'):
            sites.update(int(m[1],16) for m in VA_RE.finditer(r.get(key,'')))
        if r.get('callerfn') and name and not nids:
            callers.append((sites,name))
        elif nids or name:
            item = (name, ';'.join(sorted(nids)), anyps5, kyty, provider_fn)
            for k in nids:
                by_nid[k].append(item)
            if name:
                by_name[name].append(item)
            for k in sites:
                by_site[k].append(item)
    for sites,name in callers:
        for k in sites:
            by_site[k].extend(by_name.get(name, ()))
    return by_site,by_nid,by_name


def update_boundary(row, index):
    site, nid, names = index
    text = ' '.join((row['agc_import'], row['sink']))
    items = set()
    for m in VA_RE.finditer(text):
        items.update(site.get(int(m[1],16), ()))
    items.update(site.get(va(row['producer_va']), ()))
    for m in NID_RE.finditer(text):
        items.update(nid.get(m[1], ()))
    for symbol in re.findall(r'\b[A-Za-z_][\w$]+', text):
        items.update(names.get(symbol, ()))
    for name, nids, provider, kyty, provider_fn in sorted(items):
        annotation = ' '.join(x for x in [name, (f'[{nids}]' if nids else ''), (f'({provider})' if provider else '')] if x)
        row['agc_import'] = union(row['agc_import'], annotation)
        row['anyps5'] = union(row['anyps5'], ' — '.join(x for x in (provider,provider_fn) if x))
        row['kyty'] = union(row['kyty'], kyty)
    return len(items)


def read_observed_tsv(path):
    if not path or not Path(path).is_file():
        return []
    with open(path, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def observed_map(repo, producers_path=None):
    out = defaultdict(list)
    # Execution coverage (tools/title-startup/coverage_resolve.py): producer entry/site executed.
    for r in read_observed_tsv(producers_path):
        try:
            if r.get('executed') == '1':
                out[va(r['producer_va'])].append(f'dr-coverage executed (blocks={r.get("blocks","?")})')
        except ValueError:
            pass
    for tag in ('hairA-integ1','graph-g345'):
        file = repo/'target'/f'ps5-menu-{tag}.log'
        if not file.is_file():
            continue
        for i,line in enumerate(file.read_text(errors='replace').splitlines(),1):
            m = re.fullmatch(r'\s*ENGINE_STARTUP_SITE\s+(0x[0-9a-f]+)\s*',line,re.I)
            if m:
                value = int(m[1],16)-BIAS
                out[value].append(f'{file.name}:{i} executed breakpoint')
    return out


def shortest_path(rows):
    return min(rows, key=lambda x:(len([p for p in x.split(';') if p.strip()]), len(x), x)) if rows else ''


def merged_rows(shards, stage, bindex, observed, warnings):
    grouped = defaultdict(list)
    for shard, rows in shards.items():
        for number,r in rows:
            row = {k:r.get(norm_key(k),'') for k in FIELDS}
            row['shard'] = shard
            try:
                site = va(row['producer_va'])
                raw = row['stock_bytes'].lower().removeprefix('0x')
                stock = re.sub(r'\s+','',raw)
                row['stock_bytes'] = bytes.fromhex(stock).hex() if stock not in NA else ''
            except ValueError as exc:
                warnings.append(f'shard-{shard}.tsv:{number}: {exc}; skipped')
                continue
            row['_line'] = number
            grouped[site].append(row)
    answer, bmatches = [],0
    for site, rr in grouped.items():
        value = {k:union(*(r[k] for r in rr)) for k in FIELDS}
        value['producer_va'] = hx(site)
        value['path'] = shortest_path([r['path'] for r in rr if r['path'] not in NA])
        path_pairs = list(dict.fromkeys((r['root'],r['path']) for r in rr if r['path']))
        if len(path_pairs) > 1:
            value['notes'] = union(value['notes'], 'root paths {'+'; '.join(f'{root}={path}' for root,path in path_pairs)+'}')
        stocks = set(r['stock_bytes'] for r in rr if r['stock_bytes'])
        if len(stocks) > 1:
            short = min(stocks,key=len)
            if any(not x.startswith(short) for x in stocks):
                warnings.append(f'{hx(site)}: conflicting shard stock bytes {sorted(stocks)}')
                value['notes'] = union(value['notes'],'conflicting stock bytes: '+', '.join(sorted(stocks)))
                value['_stock_conflict'] = True
        value['stock_bytes'] = min(stocks,key=lambda a:(-len(a),a)) if stocks else ''
        readers = defaultdict(set)
        for r in rr:
            gated = [x.strip() for x in r['reader_gating'].split(';') if x.strip()]
            for i, reader in enumerate(r['readers'].split(';')):
                reader = reader.strip()
                if reader.lower() not in NA:
                    readers[reader].add(gated[i] if i < len(gated) else 'unknown')
        value['readers'] = ';'.join(readers)
        value['reader_gating'] = ';'.join(next(iter(v)) if len(v)==1 else 'unknown' for v in readers.values())
        if ambiguous := [reader for reader,gates in readers.items() if len(gates)>1]:
            value['notes'] = union(value['notes'], 'reader gate disagreement: '+', '.join(ambiguous))
        known = {r['coverage'].lower() for r in rr} & FRONTIER
        value['observed'] = union(value['observed'], *observed.get(site, ()))
        bmatches += bool(update_boundary(value,bindex))
        coverage, remarks = stage.classify(value, known) if not value.get('_stock_conflict') else ('uncovered',['reconcile stock-byte conflicts first'])
        value['notes'] = union(value['notes'], *remarks)
        value['coverage'] = coverage
        value['_priority'] = min(ORDER.index(r['shard']) for r in rr)
        value['_line'] = min(r['_line'] for r in rr if ORDER.index(r['shard']) == value['_priority'])
        answer.append(value)
    answer.sort(key=lambda r:(r['_priority'],r['_line'],r['producer_va']))
    return answer,bmatches


def indirect_rows(shards, stage, warnings, observed_targets=None):
    merged = {}
    for shard, rr in shards.items():
        for line,r in rr:
            row = {k:r.get(norm_key(k),'') for k in INDIRECT}
            try:
                address = va(row['site'])
            except ValueError as exc:
                warnings.append(f'shard-{shard}-indirect.tsv:{line}: {exc}; skipped')
                continue
            existing = merged.setdefault(address,dict.fromkeys(INDIRECT,''))
            existing.update({k:union(existing[k],row[k]) for k in INDIRECT if k != 'site'})
            existing['site'] = hx(address)
    for address, row in merged.items():
        if targets := (observed_targets or {}).get(address):
            row['receiver_expr'] = union(row['receiver_expr'], 'observed targets (dr-coverage): ' + ', '.join(targets))
    script = ['$$ SkylineVice PS5 startup census. Include after retail.exe is loaded.',
              '$$ CDB: $$< ' + (REPO/'target/census/indirect-witness.cdb').as_posix() + ' (then continue the normal runner).',
              '$$ First hit per installed site. No title execution is started by this file.',
              '.expr /s masm', '.echo CENSUS_INDIRECT_WITNESSES_BEGIN']
    skipped = []
    for address,row in sorted(merged.items()):
        checked, why = stage.witness(address)
        if checked:
            script.append(checked)
            row['cdb_log_command'] = checked
        else:
            skipped.append((row['site'], why))
            script.append(f'$$ {row["site"]}: {why}; see unresolved_indirect.tsv for stock target query.')
    script += ['.echo CENSUS_INDIRECT_WITNESSES_READY', '']
    return list(merged.values()), '\n'.join(script), skipped


def nearest(row, repo):
    if row['nearest_module']:
        return row['nearest_module']
    root = repo/'crates/skylinevice-arena-host/src'
    # Use operation-specific templates, not a generic renderer path.
    candidates = ((r'0135DB40|025D58D0|0386BC10|014CCAA0|014C9990|raw.buffer|typed.buffer','sched/startup_row180_tiled_raw_buffers.rs'),
                  (r'01BC9780|08516FE0|0386A690|target.view|texture.view','post/startup_deferred_frame_targets.rs'),
                  (r'01BCBCD0|01BC6540|texture.backing','ui/startup_ui_material.rs' if 'menuui' in row['shard'] else 'prim/startup_txd_view.rs'),
                  (r'02C16D50|02C1F370|vertex|index.upload','effects/startup_geometry_arena.rs'),
                  (r'videoout|present|submit','frame/startup_regular_targets.rs'),
                  (r'audioout2','av/audio_out2.rs'), (r'02F38DC0|marker|completion','sched/startup_row180_completion.rs'))
    shape = row['sink']+' '+row['kind']+' '+row['agc_import']
    for pat,name in candidates:
        if re.search(pat,shape,re.I) and (paths := sorted(root.rglob(name)) or sorted((repo/'crates/sv-av/src').rglob(name.rsplit('/',1)[-1]))):
            return paths[0].relative_to(repo).as_posix()+' (shape match)'
    return 'unmatched'


def owner_ranges(value):
    out=[]
    for part in atoms(value):
        remaining = list(re.finditer(r'(?i)(?:0x)?([0-9a-f]{7,8})\s*(?:\.\.|[–-])\s*(?:0x)?([0-9a-f]{7,8})\b',part))
        for match in remaining:
            one,two = (int(s,16) for s in match.groups())
            if one <= two:
                out.append((one,two+8))
        for match in VA_RE.finditer(part):
            if len(match[1]) >= 7 and not any(m.start() <= match.start() < m.end() for m in remaining):
                one=int(match[1],16)
                out.append((one,one+8))
    return out


def pack(rows,stage):
    """Connected conflict components stay together; uncertain owners are triage."""
    candidates, deferred = [],[]
    for row in rows:
        if row['coverage'] != 'uncovered':
            continue
        address=va(row['producer_va']); length=len(row['stock_bytes'])//2
        owners=owner_ranges(row['owner_cell'])
        if not owners or not length or row.get('_stock_conflict'):
            deferred.append((row, 'owner or patch window not proved'))
            continue
        windows=[(address,address+length)]
        windows.extend((lo-BIAS,hi-BIAS) for lo,hi,_,_ in stage.windows(address+BIAS,address+BIAS+length))
        for m in re.finditer(r'(?i)patch window\s*[:=]?\s*(?:0x)?([0-9a-f]{7,8})\s*(?:\.\.|[–-])\s*(?:0x)?([0-9a-f]{7,8})',row['notes']):
            lo,hi=(int(x,16) for x in m.groups())
            if hi>=lo:
                windows.append((lo,hi+1))
        candidates.append((row,owners,windows))
    # Every detected owner/window conflict is kept in the same assignment.
    parent=list(range(len(candidates)))
    def find(i):
        while i != parent[i]:
            parent[i]=parent[parent[i]]; i=parent[i]
        return i
    for n in (1,2):
        intervals=sorted((lo,hi,i) for i,x in enumerate(candidates) for lo,hi in x[n])
        active=[]
        for lo,hi,i in intervals:
            active=[(end,j) for end,j in active if end>lo]
            for _,j in active:
                a,b=find(i),find(j)
                if a!=b: parent[max(a,b)]=min(a,b)
            active.append((hi,i))
    components=defaultdict(list)
    for i,(r,_,_) in enumerate(candidates):
        components[find(i)].append(r)
    packages=[]; current=[]
    for part in sorted(components.values(),key=lambda g:(g[0]['_priority'],g[0]['_line'])):
        if len(part)>8:
            deferred.extend((r,'shared owner/window component exceeds batch cap') for r in part)
            continue
        if current and (len(current)+len(part)>8 or len(current)>=3 and part[0]['_priority']!=current[0]['_priority']):
            if len(current)>=3: packages.append(current)
            else: deferred.extend((r,'no independent 3–8 batch') for r in current)
            current=[]
        current+=part
    if current and len(current)<3 and packages and len(packages[-1])+len(current)<=8:
        packages[-1]+=current
    elif len(current)>=3:
        packages.append(current)
    else:
        deferred.extend((r,'no independent 3–8 batch') for r in current)
    return packages,sorted(deferred,key=lambda x:(x[0]['_priority'],x[0]['_line']))


def report(rows, indirect, bcount, bmatches, loaded, missing, stage, skipped, warnings, repo):
    count=Counter(row['coverage'] for row in rows)
    for row in rows:
        row['nearest_module']=nearest(row,repo)
    packages,deferred=pack(rows,stage)
    assert sum(map(len,packages))+len(deferred)==count['uncovered']
    out=['# PS5 retail startup producer census','',
         ('**Partial snapshot.** Missing shard inputs: '+', '.join(missing)+'.' if missing else '**All requested shard input files joined.**'),'',
         f'- Unique reported producer sites: **{len(rows)}**; native **{count["native"]}**; stock-guarded **{count["guarded"]}**; uncovered **{count["uncovered"]}**.',
         f'- Unique unresolved indirect sites: **{len(indirect)}**; byte-gated CDB witnesses **{len(indirect)-len(skipped)}**; not armable on this stage **{len(skipped)}**.',
         f'- Boundary evidence: {bcount} provider/caller inventory rows; matched {bmatches} producer sites. Inventory-only imports are not counted as reachable.',
         f'- Arena install: {len(stage.patch_windows)} tracked executable writes; staged SHA-256 `{stage.stage_sha}`; baseline SHA-256 `{stage.old_sha}`.',
         '- All graph paths, target sets, and reader gates are static unless a dated run receipt or shard witness is cited. An installed native arm is not evidence that the caller passes admission or a GPU consumer ran.',
         '- Shard order is the requested implementation priority; within a shard, preserve ledger order, not a claim about a dynamic schedule. Counts are by ELF instruction VA; one cut can have multiple roots or sinks.',
         '', '## Shards', '', '| Shard | Input rows | Indirect rows | Shard report |','|---|---:|---:|---|']
    for shard,(p,i,m) in loaded.items():
        link=f'[report]({m.name})' if m.is_file() else 'missing'
        if shard == 'boundary' and p == i == 'missing' and bcount:
            out.append('| boundary | inventory only | — | [provider inventory](boundary.tsv), [exact callers](boundary-callers.tsv) |')
        else:
            out.append(f'| {shard} | {p} | {i} | {link} |')
    out+=['','## Independent work packages','',f'{len(packages)} package(s), {sum(map(len,packages))} assigned producers; {len(deferred)} require triage. Shared known owners or overlapping patch windows stay in the same batch, not in competing batches. Verify owner admission, original continuation, reader gates and lifetimes before integration.','']
    if not packages:
        out.append('No 3–8-cut package is supported by the current input.')
    for i,rr in enumerate(packages,1):
        roots=list(dict.fromkeys(ORDER[x['_priority']] for x in rr))
        out += [f'### P{i:02}: {" → ".join(roots)} ({len(rr)})']
        for r in rr:
            out.append(f'- `{r["producer_va"]}` → {r["sink"] or "unknown sink"}; owner `{r["owner_cell"]}`; {r["nearest_module"]}.')
        out.append('')
    out+=['','## Ordered uncovered producers','', '| Primary shard | Producer VA | Sink / kind | Owner | Nearest module | Assignment |','|---|---|---|---|---|---|']
    assignment={r['producer_va']:f'P{i:02}' for i,rr in enumerate(packages,1) for r in rr}
    assignment.update((r['producer_va'],why) for r,why in deferred)
    esc=lambda s:s.replace('|','\\|').replace('\n',' ')
    for r in rows:
        if r['coverage']=='uncovered':
            out.append('| '+' | '.join(map(esc,[ORDER[r['_priority']],r['producer_va'],union(r['sink'],r['kind']),r['owner_cell'],r['nearest_module'],assignment[r['producer_va']]]))+' |')
    if skipped:
        out+=['','## Indirect sites not armable in this stage','']+[f'- `{site}`: {why}.' for site,why in skipped]
    if warnings:
        out+=['','## Input warnings','']+['- '+v for v in warnings]
    out+=['','## Artifacts','','- [census.tsv](census.tsv)','- [unresolved_indirect.tsv](unresolved_indirect.tsv)','- [indirect-witness.cdb](indirect-witness.cdb)','']
    return '\n'.join(out), count, len(packages), len(deferred)


def walker_input(folder):
    ds = json.loads((folder/'static_boundary.json').read_text(encoding='utf-8'))
    products = json.loads((folder/'static_producers.json').read_text(encoding='utf-8'))
    indirect = json.loads((folder/'static_indirect.json').read_text(encoding='utf-8'))
    rows = []
    for i,p in enumerate(products,2):
        names, providers, kyty = [], [], []
        for index in p['import_ids']:
            record = ds['registry'][index]
            evidence = record.get('provider_evidence') or {}
            names.append(' '.join(x for x in (evidence.get('import_symbol',''), record['nid']) if x))
            providers.append(evidence.get('anyps5_status',''))
            kyty.append(evidence.get('kyty_status',''))
        path = shortest_path([';'.join(e[0] for e in v) for v in p['paths'].values()])
        readers = list(dict.fromkeys(r[0] for rs in p['readers'].values() for r in rs))
        kinds = [str(x[2]) for x in p['boundary'] if x[0] in ('pool','seed')]
        row = dict(root=';'.join(p['paths']), path=path, producer_va=p['site'], stock_bytes=p['stock_bytes'],
                   sink=f'{p["sink"]} {p["sink_name"]}', agc_import=union(*names), anyps5=union(*providers),
                   kyty=union(*kyty), kind=union(*kinds), owner_cell=';'.join(p['cells']),
                   readers=';'.join(readers), reader_gating=';'.join(['unknown']*len(readers)),
                   notes=f'generic static candidate; {p["site_kind"]}; {p["function"]} {p["function_name"]}; args {p["args"]}; field candidates {p["fields"]}')
        rows.append((i,{norm_key(k):v for k,v in row.items()}))
    edges = [(i, dict(site=r['site'], function=f'{r["function"]} {r["function_name"]}', root=';'.join(r['roots']),
                      receiverexpr=r['receiver'], cdblogcommand=r['cdb'])) for i,r in enumerate(indirect,2)]
    return rows,edges


def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--census-dir',type=Path,default=REPO/'target/census')
    p.add_argument('--strict',action='store_true',help='write partial artifacts but fail if any input is missing/invalid')
    p.add_argument('--observed-producers',type=Path,default=None,
                   help='observed_producers.tsv from coverage_resolve.py (default: CENSUS_DIR/observed_producers.tsv if present)')
    p.add_argument('--observed-indirect',type=Path,default=None,
                   help='observed_indirect.tsv from coverage_resolve.py (default: CENSUS_DIR/observed_indirect.tsv if present)')
    p.add_argument('--indirect-candidates',type=Path,nargs='?',const=True,default=None,
                   help='add static CHA candidate edges from indirect-candidates.tsv (default CENSUS_DIR/indirect-candidates.tsv; '
                        'build it with indirect_candidates.py) and write indirect-candidate-reach.tsv: producers reachable '
                        'from the roots only through those edges')
    p.add_argument('--cha-facts',type=Path,default=None,help='IDA CHA facts dir (default CENSUS_DIR/cha)')
    p.add_argument('--walker-input',action='append',default=[],metavar='SHARD=DIR',
                   help='merge optional generic IDA walker raw output under a known shard name')
    args=p.parse_args()
    folder=args.census_dir
    folder.mkdir(parents=True,exist_ok=True)
    warnings,missing=[],[]
    sr,ir,loaded={},{},{}
    for shard in ORDER:
        prefix=folder/f'shard-{shard}'
        pn,in_,mn=prefix.with_suffix('.tsv'),prefix.with_name(prefix.name+'-indirect.tsv'),prefix.with_suffix('.md')
        producer=read_tsv(pn,warnings,FIELDS)
        indirect=read_tsv(in_,warnings,INDIRECT)
        if producer is not None: sr[shard]=producer
        if indirect is not None: ir[shard]=indirect
        if shard!='boundary' or pn.exists() or in_.exists() or mn.exists():
            missing.extend(v.name for v,ok in ((pn,producer is not None),(in_,indirect is not None),(mn,mn.is_file())) if not ok)
        loaded[shard]=('missing' if producer is None else len(producer),'missing' if indirect is None else len(indirect),mn)
    for item in args.walker_input:
        name, sep, path = item.partition('=')
        if not sep or name not in ORDER or not path:
            p.error(f'invalid --walker-input {item!r}')
        pp, uu = walker_input(Path(path))
        sr.setdefault(name, []).extend(pp)
        ir.setdefault(name, []).extend(uu)
        loaded[name]=(len(sr[name]),len(ir[name]),loaded[name][2])
    boundary=[]
    for path in (folder/'boundary.tsv',folder/'boundary-callers.tsv'):
        rr=read_tsv(path,warnings)
        if rr is None: missing.append(path.name)
        else: boundary+=rr
    stage=Stage(REPO)
    op = args.observed_producers or folder/'observed_producers.tsv'
    oi = args.observed_indirect or folder/'observed_indirect.tsv'
    observed_targets = defaultdict(list)
    for r in read_observed_tsv(oi):
        try:
            observed_targets[va(r['site'])].append(r['target'] if r.get('count') in (None, '') else f"{r['target']} x{r['count']}")
        except (ValueError, KeyError):
            pass
    rows,bmatches=merged_rows(sr,stage,boundary_index(boundary),observed_map(REPO,op),warnings)
    indirect,script,skipped=indirect_rows(ir,stage,warnings,observed_targets)
    markdown,count,packages,deferred=report(rows,indirect,len(boundary),bmatches,loaded,missing,stage,skipped,warnings,REPO)
    atomic_text(folder/'census.tsv',tsv_text(FIELDS,rows))
    atomic_text(folder/'unresolved_indirect.tsv',tsv_text(INDIRECT,indirect))
    atomic_text(folder/'indirect-witness.cdb',script)
    atomic_text(folder/'census.md',markdown)
    cha_new=None
    if args.indirect_candidates is not None:
        sys.path.insert(0,str(Path(__file__).resolve().parent))
        import indirect_candidates as ic
        cpath=folder/'indirect-candidates.tsv' if args.indirect_candidates is True else args.indirect_candidates
        res,nroots,n0,n1=ic.reach_report(folder,args.cha_facts or folder/'cha',cpath,rows)
        cols='producer_va function shard kind coverage hops direct_hops first_candidate_site'.split()
        atomic_text(folder/'indirect-candidate-reach.tsv',tsv_text(cols,res))
        cha_new=dict(roots=nroots,funcs_direct=n0,funcs_with_candidates=n1,producers_newly_reachable=len(res),
                     uncovered=sum(1 for r in res if r['coverage']=='uncovered'))
    print(json.dumps(dict(cha=cha_new,producers=len(rows),native=count['native'],guarded=count['guarded'],uncovered=count['uncovered'],
              unresolved=len(indirect),observed_sites=len(observed_targets),armed=len(indirect)-len(skipped),packages=packages,triage=deferred,missing=missing,warnings=warnings)))
    return int(args.strict and bool(missing or warnings))


if __name__ == '__main__':
    raise SystemExit(main())
