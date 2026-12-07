#!/usr/bin/env python3
"""Join historical menu-x1 evidence to an offline attach and source inventory.

Usage: py -3.12 tools/census/r24_gate_join.py D:/SkylineVice/target
Run from the branch to audit. No title, DLL, or generated machine code is run.
A stock hit never proves native admission. Source-only hits are triage inputs,
not installed traps; exact planted traps and installed imports come from PE bytes.
"""

import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
import csv
from dataclasses import dataclass
from functools import lru_cache
from pathlib import Path
import re
import sys

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / 'tools/title-startup'))
import census_join  # type: ignore[reportMissingImports]  # noqa: E402
from census_join import BIAS, Stage, va  # type: ignore[reportMissingImports]  # noqa: E402


class AttributedImage(census_join.TrackedImage):
    """Keep the installer frame when a central patch helper wrote the bytes."""

    def __setitem__(self, key, value):
        previous = len(self.writes)
        super().__setitem__(key, value)
        if len(self.writes) == previous:
            return
        frame = sys._getframe(1)
        while frame:
            file = Path(frame.f_code.co_filename)
            if 'installers' in file.parts and frame.f_code.co_name not in {
                    'app_retarget', 'replace_instructions', 'raw_patch', 'retarget_call', 'patch'}:
                lo, hi, _, _ = self.writes[-1]
                self.writes[-1] = (lo, hi, file.relative_to(REPO).as_posix(), frame.f_lineno)
                break
            frame = frame.f_back


census_join.TrackedImage = AttributedImage

FIELDS = ('pkg root site_elf function kind owner condition stock_evidence '
          'observed_or_static fix_status note reached_on_menu').split()
PKG = 'c12'
# observed_or_static values whose site or replaced cut has a menu-x1 stock hit. Everything else
# (static-guard, static-stock-trap, source-candidate, static-owner-refusal) is only installed
# bytes or lexical source: absence of a hit is not unreachability, but merge_gates.py must not
# count it as a menu-path gate until a boot witness reaches it.
REACHED = {'stock-observed-site', 'stock-report-attributed', 'source-candidate-stock-cut-observed',
           'static-guard-stock-cut-observed', 'stock-trap-site-observed', 'native-log-observed'}
# Roots that are scheduler-pool rows (never observed on the main/frame thread in menu-x1).
ROW_ROOT = re.compile(r'^row\d+:')
FIRST_ANCHOR = 'counted_startup_group_kick'
WITNESS = ('witness: root tie unresolved by thread/tick evidence; r25 boot must log tid+ticks at the '
           'competing root entries (row callback 064E8D28/069A1164/025D3700, scheduler 0449C0F1, pump '
           '0449A460 / 0318C870) or a >=0x800-byte stack at this sample so the return before the shared tail is visible; ')
SCOPES = ('skylinevice-arena-host', 'sv-frame', 'sv-effects', 'sv-quality')
ADDRESS = re.compile(r'(?<![\da-f])(?:0x)?([\da-f]{5,8})(?![\da-f])', re.I)
FRAME = re.compile(r'^([0-9A-F]{8})(?:[^@]*@([0-9A-F]{8}))?')
FN = re.compile(r'\bfn\s+(\w+)\s*(?:<[^;{]*?>\s*)?\(')
CALL = re.compile(r'\b(\w+)\s*(?:::<[^;{]*?>\s*)?\(')
KEYWORDS = re.compile(r'refus|declin|\bbail\b|\bud2\b|int[ _-]?41\b|unported|'
                      r'\\x0f\\x0b|\\xcd\\x41|\b[\da-f]*?(?:0f0b|cd41)[\da-f]*\b', re.I)
CHECK = re.compile(r'\b(?:bail!|ensure!|log_begin_decline|(?:with_)?context\b)\s*\('
                   r'|\breturn\s+(?:Err\s*\(|Ok\s*\((?=false\b|None\b|0\b))')
ROOTS = {
    0x0113C130: 'frame:0113C130', 0x01988680: 'frame:01988680',
    0x0318C870: 'update:initial-frame:0318C870', 0x01A1E520: 'frame:01A1E520',
    0x025D63E0: 'frame:025D63E0', 0x000E7FE0: 'frame:000E7FE0',
    0x08BD10E0: 'frame:08BD10E0', 0x025D47A0: 'frame:025D47A0',
    0x08C88AB0: 'frame:08C88AB0', 0x03113D70: 'frame:03113D70',
    0x08521F70: 'frame-output:08521F70', 0x01A1FFA0: 'menuui:01A1FFA0',
    0x02638450: 'menuui:02638450', 0x04498840: 'postgroup:04498840',
    0x041E2DC0: 'audio:041E2DC0', 0x0847C630: 'thread-entry:0847C630',
    0x0524A430: 'startup-manager:0524A430', 0x085434B0: 'renderer-init:085434B0',
    0x03C5E790: 'update:pump-init-8:03C5E790', 0x064B0F40: 'update:pump-init-8:064B0F40',
    0x0449C360: 'skeleton:0449C360', 0x0449A460: 'update:pump:0449A460',
}


def tsv(path):
    with path.open(encoding='utf-8-sig', newline='') as stream:
        for number, row in enumerate(csv.DictReader(stream, delimiter='\t'), 2):
            yield number, row


def add_index(index, key, item):
    if key:
        index[key].append(item)


def hexes(text):
    return [int(word, 16) for word in ADDRESS.findall(text)]


def loc(address):
    return f'{address:08X}'


def frames(text):
    return [(int(m[1], 16), int(m[2], 16) if m[2] else None)
            for part in text.split(' <- ') if (m := FRAME.match(part))]


def short(text):
    return ' '.join(text.split())


def row(root, site, function, kind, owner, condition, evidence, status, resolution, note):
    return dict(zip(FIELDS, (PKG, root, loc(site) if site else '', function, kind,
                            owner, short(condition), short(evidence), status, resolution, short(note),
                            'yes' if status in REACHED else 'no'),
                    strict=True))


class Walk:
    def __init__(self, census, stage, tree):
        self.stage = stage
        self.roots = ROOTS.copy()
        for _, entry in tsv(census / 'stock-pending-rows.tsv'):
            for field in ('snapshot_callback_elf', 'dispatch_body_elf'):
                for pc in hexes(entry[field]):
                    label = f'row{entry["row"]}:{loc(pc)}'
                    if pc not in self.roots:
                        self.roots[pc] = label
                    elif pc not in ROOTS and label not in self.roots[pc].split('/'):
                        self.roots[pc] += '/' + label
        self.edges = defaultdict(list)
        for line, entry in tsv(census / 'menu-x1-indirect.tsv'):
            if int(entry['exact_count'] or '0') > 0:
                self.edges[va(entry['target'])].append((va(entry['caller']), va(entry['site']),
                                                       f'menu-x1-indirect.tsv:{line} exact'))
        for line, entry in tree:
            if entry['evidence'] not in ('svtr-cfi-caller', 'svtr-exact-site'):
                continue
            for (callee, _), (caller, ret) in zip(chain := frames(entry['call_chain']), chain[1:]):
                cuts = self.calls_ending(ret)
                for site, target in cuts:
                    if target == callee:
                        edge = (caller, site, f'menu-path-tree.tsv:{line} + baseline direct CALL')
                        if not any((c, s) == edge[:2] for c, s, _ in self.edges[callee]):
                            self.edges[callee].append(edge)

    @lru_cache(maxsize=None)
    def calls_ending(self, ret):
        if ret is None:
            return ()
        result = []
        for size in range(2, 9):
            site = ret - size
            ins = next(self.stage.md.disasm(self.stage.old.read(site + BIAS, size), site + BIAS, 1), None)
            if ins and ins.mnemonic == 'call' and ins.size == size:
                op = ins.operands[0]
                result.append((site, op.imm - BIAS if op.type == 2 else None))
        return tuple(result)

    def root(self, entry):
        original = va(entry['root']) if entry['root'] else None
        if entry['root_kind'] not in ('oldest_visible', 'unresolved'):
            return f'{entry["root_kind"]}:{entry["root"]}', 'sample root', entry['root_evidence']
        flow = list(reversed(frames(entry['call_chain'])))
        expected = []
        for (fn, ret), (callee, _) in zip(flow, flow[1:]):
            cuts = self.calls_ending(ret)
            exact = {site for site, target in cuts if target == callee}
            if exact:
                expected.append(exact)
            elif len(cuts) == 1:
                expected.append({cuts[0][0]})
        candidates = []
        for path in entry['static_root_paths'].split(' | '):
            label, _, route = path.partition('=')
            if not route or route == 'direct caller only (path not expanded)':
                continue
            # Compare ordered callsites, never scheduler timing or proximity.
            sites = hexes(route)
            if '>' in route and sites and label.startswith('frame:'):
                label = ROOTS.get(sites[0], f'frame-local:{loc(sites[0])}')
            if label == 'menuui:01A1E599' and route == '01A1E599':
                # A row naming the site as its own root adds no incoming edge.
                continue
            score = 0
            for options in expected:
                index = next((i for i, site in enumerate(sites) if site in options), None)
                if index is not None:
                    score += 1
                    sites = sites[index + 1:]
            candidates.append((score, label, route))
        best = max((score for score, _, _ in candidates), default=0)
        # A registered root already in the observed chain wins over reachability
        # from another root that happens to call the same producer.
        for fn, _ in flow:
            if fn in self.roots:
                return self.roots[fn], 'sample root (catalog reconciled)', f'catalog + CFI function {loc(fn)}'
        visited = set()
        pending = [(original, ())] if original else []
        stitched = {}
        while pending:
            node, trace = pending.pop(0)
            if node in visited:
                continue
            visited.add(node)
            if node in self.roots:
                stitched[self.roots[node]] = trace
                continue
            for caller, site, source in sorted(self.edges[node]):
                pending.append((caller, trace + (f'{loc(caller)}@{loc(site)} [{source}]',)))
        if len(stitched) == 1:
            root, trace = next(iter(stitched.items()))
            return root, 'static graph candidate', ' <- '.join(trace)
        picks = [(label, route) for score, label, route in candidates if score == best]
        labels = sorted({label for label, _ in picks} | set(stitched))
        evidence = '; '.join(f'{label}={route}' for label, route in picks)
        if len(labels) == 1:
            return labels[0], 'static path candidate', f'{best} ordered stock callsite matches; {evidence}'
        reason = (f'{best} ordered stock callsite matches; roots={" / ".join(labels)}; {evidence}')
        if len(labels) > 1:
            return f'root-ambiguous:{entry["root"] or entry["producer_va"]}', 'root ambiguous', reason
        return f'root-unknown:{entry["root"] or entry["producer_va"]}', 'root unknown', 'no expanded root route'


def nested_label(labels):
    """update:pump*/skeleton:* labels of one mode are one nested invocation, not competitors."""
    chains = [l for l in labels if l.startswith(('update:', 'skeleton:'))]
    if len(chains) != len(labels) or len(labels) < 2:
        return None
    modes = {m[1] for l in labels if (m := re.search(r'(?:pump-init-|mode 0x|modes? )(\w+)', l))}
    pumps = [l for l in labels if l.startswith('update:')]
    if len(pumps) == 1 and len(modes) <= 1 or (len(pumps) == 1 and 'modes 4+8' in ' '.join(labels)):
        return ' > '.join(sorted(labels, key=lambda l: (not l.startswith('update:'), l)))
    return None


def resolve_roots(tree, roots, anchor_ticks):
    """Tie-break competing oldest_visible roots with observed evidence only.

    Eliminate: (E1) scheduler-pool row roots when the sample precedes the first scheduler anchor;
    (E2) row roots on a thread where no row root of any kind is observed in the unambiguous
    samples (main/frame thread). Then (E3) merge same-mode update-pump/skeleton layers as one
    nested invocation, and (E4) pick the candidate that brackets the sample on its own thread:
    the nearest unambiguous samples before and after on that thread name the same candidate with
    no other root between them. Anything else stays ambiguous with the witness spelled out.
    """
    seen = defaultdict(list)
    row_threads = set()
    for n, entry in tree:
        label, status, _ = roots[n]
        if status != 'root ambiguous' and not label.startswith(('root-unknown', 'root-ambiguous')):
            seen[entry['thread']].append((int(entry['first_ticks'] or 0), label, n))
            if ROW_ROOT.match(label) or label.startswith('scheduler-row:'):
                row_threads.add(entry['thread'])
    for samples in seen.values():
        samples.sort()
    out = {}
    for n, entry in tree:
        label, status, proof = roots[n]
        if status != 'root ambiguous':
            continue
        match = re.search(r'roots=(.*?); ', proof)
        cands = [c.strip() for c in match[1].split(' / ')] if match else []
        ticks, thread = int(entry['first_ticks'] or 0), entry['thread']
        steps = []
        if ticks < anchor_ticks and any(ROW_ROOT.match(c) for c in cands):
            cands = [c for c in cands if not ROW_ROOT.match(c)]
            steps.append('E1 before first scheduler anchor')
        if thread not in row_threads and any(ROW_ROOT.match(c) for c in cands) \
                and any(not ROW_ROOT.match(c) for c in cands):
            cands = [c for c in cands if not ROW_ROOT.match(c)]
            steps.append(f'E2 thread {thread} hosts no scheduler row root in menu-x1')
        if len(cands) > 1 and (merged := nested_label(cands)):
            cands = [merged]
            steps.append('E3 same-mode pump/skeleton layers are one nested invocation')
        if len(cands) > 1:
            samples = seen.get(thread, [])
            before = [s for s in samples if s[0] <= ticks]
            after = [s for s in samples if s[0] >= ticks]
            if before and after and before[-1][1] == after[0][1] and before[-1][1] in cands:
                cands = [before[-1][1]]
                steps.append(f'E4 same-thread samples tree:{before[-1][2]}/{after[0][2]} bracket it')
        if len(cands) == 1 and steps:
            out[n] = (cands[0], 'resolved: ' + '; '.join(steps), proof)
        elif steps:
            out[n] = (label, 'root ambiguous', f'after {"; ".join(steps)}: {" / ".join(cands)}; ' + proof)
    return out


class Menu:
    def __init__(self, target, stage):
        self.tree = list(tsv(target / 'census/menu-path-tree.tsv'))
        self.walk = Walk(target / 'census', stage, self.tree)
        self.first = {(va(r['producer_va']), r['primitive']): n for n, r in
                      tsv(target / 'rendermap/menu-x1/report/producer-first-hit.tsv')}
        self.work = {(va(r['producer_va']), r['primitive']): n for n, r in
                     tsv(target / 'rendermap/menu-x1/report/worklist.tsv')}
        self.phases = defaultdict(list)
        for n, r in tsv(target / 'rendermap/menu-x1/report/producer-phases.tsv'):
            add_index(self.phases, (r['thread'], r['first_ticks'], r['sample_site'],
                                    va(r['producer_va']), r['primitive']), n)
        self.boundary = defaultdict(list)
        for n, r in tsv(target / 'rendermap/menu-x1/report/boundary-hits.tsv'):
            add_index(self.boundary, (r['stub_elf_va'], r['import_symbol']), n)
        self.by_site = defaultdict(list)
        self.callers = defaultdict(set)
        self.roots = {}
        for n, entry in self.tree:
            site = va(entry['producer_va'])
            self.by_site[site].append(n)
            self.roots[n] = self.walk.root(entry)
        anchors = [int(r['ticks']) for _, r in tsv(target / 'rendermap/menu-x1/report/scheduler-anchors.tsv')
                   if r['name'] == FIRST_ANCHOR and r['ticks']]
        self.resolved = resolve_roots(self.tree, self.roots, min(anchors, default=0))
        self.roots.update(self.resolved)
        for n, entry in self.tree:
            site = va(entry['producer_va'])
            if entry['evidence'] in ('svtr-cfi-caller', 'svtr-exact-site'):
                chain = frames(entry['call_chain'])
                for (callee, _), (fn, ret) in zip(chain, chain[1:]):
                    self.callers[fn].add(n)
                    for cut, destination in self.walk.calls_ending(ret):
                        if destination == callee:
                            self.callers[cut].add(n)
                if chain:
                    self.callers[chain[0][0]].add(n)
        self.census = {va(r['producer_va']): (n, r) for n, r in tsv(target / 'census/census.tsv')}

    def evidence(self, n, entry):
        key = (va(entry['producer_va']), entry['primitive'])
        refs = [f'menu-path-tree.tsv:{n}', f'producer-first-hit.tsv:{self.first[key]}']
        if key in self.work:
            refs.append(f'worklist.tsv:{self.work[key]}')
        phase = (entry['thread'], entry['first_ticks'], entry['sample_site'], *key)
        if phase in self.phases:
            refs.append(f'producer-phases.tsv:{",".join(map(str, self.phases[phase]))}')
        boundary = self.boundary[entry['sample_site'], entry['primitive']]
        if boundary:
            refs.append('boundary-hits.tsv:' + ','.join(map(str, boundary[:5])) + ' (sink only)')
        return '; '.join(refs)

    def reach(self, site):
        exact = self.by_site.get(site, ())
        trace = sorted(self.callers.get(site, set()) - set(exact))
        rows = [*exact, *trace]
        roots = sorted({self.roots[n][0] for n in rows})
        evidence = (f'menu-path-tree.tsv rows {",".join(map(str, rows[:12]))} ({len(rows)} paths); '
                    + ('producer report hit' if exact else 'sampled function entry / corroborated callsite')
                    if rows else 'no exact producer/entry/callsite match; absence is not unreachability')
        return ' / '.join(roots), evidence, bool(rows)


@dataclass(frozen=True)
class Install:
    site: int
    owner: str
    installer: str
    asm: str
    bridges: tuple[str, ...]
    traps: tuple[int, ...]
    destinations: tuple[int, ...]
    bounded: bool


def installed(stage):
    for rva in stage.starts:
        owners = sorted(stage.by_start[rva])
        if all(stage.old.read(rva, hi - rva) == stage.new.read(rva, hi - rva) for _, hi, _, _ in owners):
            continue
        ins = stage.instruction(rva)
        if not ins:
            continue
        bridges, traps, destinations, bounded = [], [], [], False
        if ins.mnemonic in ('ud2', 'int', 'int3', 'hlt'):
            traps.append(rva)
        elif ins.mnemonic in ('jmp', 'call') and ins.operands:
            op = ins.operands[0]
            if op.type == 2:
                if stage.new.section(op.imm) == b'.svtext':
                    bridges, traps, destinations, bounded = stage.thunk(op.imm)
            elif op.type == 3 and ins.op_str.startswith('qword ptr [rip'):
                lib, symbol = stage.new.imports.get(rva + ins.size + op.mem.disp, ('', ''))
                if 'skylinevice' in lib.lower():
                    bridges.append(symbol)
        writer, line = owners[-1][2:]
        yield Install(rva - BIAS, f'{writer}:{line}', writer,
                      f'{ins.mnemonic} {ins.op_str}'.strip(), tuple(bridges), tuple(traps),
                      tuple(destinations), bounded)


def menu_rows(menu, stage, by_site):
    seen = set()
    for n, entry in menu.tree:
        site = va(entry['producer_va'])
        root, status, proof = menu.roots[n]
        current = menu.census.get(site)
        source = current[1].copy() if current else dict(producer_va=loc(site), stock_bytes='', notes='')
        if 'stock_bytes' not in source:
            source['stock_bytes'] = ''
        kind, details = stage.classify(source, {entry['coverage_r21_census']})
        install = by_site.get(site)
        if install and install.bridges and kind == 'uncovered':
            details.append('bridge found but role/admission at this site not established')
        if entry['primitive'].startswith('unmapped:') and kind == 'uncovered':
            details.append('report attribution has no proven sink; uncovered means unknown, not a proven console operation')
        condition = ('exact installed trap reachable from this cut' if kind == 'guarded' else
                     'current stage has a bridge arm; stock-input acceptance unverified' if kind == 'native' else
                     'no proven exact owner; inspect earliest replacing ancestor and caller admission')
        seen.add((site, entry['primitive']))
        yield row(root, site, entry['primitive'], kind, install.owner if install else '', condition,
                  menu.evidence(n, entry), 'stock-observed-site' if entry['evidence'].startswith('svtr-') else
                  'stock-report-attributed', 'open',
                  f'{WITNESS if status == "root ambiguous" else ""}'
                  f'input root {entry["root_kind"]}:{entry["root"]}; {status}: {proof}; '
                  f'{entry["path"]}; {"; ".join(details)}')
    if seen != set(menu.first) or not set(menu.work) <= seen:
        raise ValueError(f'partial menu input: missing first-hit={set(menu.first) - seen}, missing worklist={set(menu.work) - seen}')


def trap_rows(menu, stage, installs):
    for item in installs:
        if not item.traps:
            continue
        root, evidence, reached = menu.reach(item.site)
        for trap in item.traps:
            op = stage.instruction(trap)
            if not op:
                continue
            preds = []
            # Decode candidates ending at or branching to the trap. An adjacent
            # byte window is not a full predicate through the thunk's CFG.
            for d in range(2, 16):
                pc = trap - d
                ins = stage.instruction(pc)
                if (ins and ins.size == d and ins.mnemonic.startswith('j') and
                        ins.operands and ins.operands[0].type == 2):
                    preds.append(f'{ins.mnemonic} {ins.op_str}' +
                                 (' taken' if ins.operands[0].imm == trap else ' fallthrough'))
            condition = (f'{op.mnemonic} {op.op_str} at emitted PE RVA {loc(trap)}; '
                         + (f'local branch candidates: {", ".join(preds)}' if preds else
                            'direct trap at cut' if trap == item.site + BIAS else 'path predicate not reconstructed'))
            yield row(root or 'unattributed', item.site, ', '.join(item.bridges) or item.asm,
                      'guarded', item.owner, condition, evidence,
                      'static-guard-stock-cut-observed' if reached else 'static-guard', 'open',
                      'Installed bytes; stock cut hit does not observe the native trap. '
                      f'Thunk traversal bounded={item.bounded}. Replay must supply matching guard discriminants.')


def stock_trap_rows(menu, stage):
    links = defaultdict(list)
    trap_name = re.compile(r'\b(?:INT[ _-]?41|UD2)\b', re.I)
    for site, (n, entry) in menu.census.items():
        # Actual bytes at an explicit sink address distinguish trap assertions
        # from pool globals and the producer references in the same field.
        sink = entry['sink']
        if trap_name.search(sink):
            for address in set(hexes(sink)):
                if stage.old.read(address + BIAS, 2) in (b'\xcd\x41', b'\x0f\x0b'):
                    links[address].append((site, n, entry))
    for address, refs in sorted(links.items()):
        root, evidence, reached = menu.reach(address)
        stock = stage.old.read(address + BIAS, 2)
        staged = stage.new.read(address + BIAS, 2)
        active = sorted(site for site, _, _ in refs if site in menu.by_site)
        if not root:
            roots = {menu.roots[n][0] for site in active for n in menu.by_site[site]}
            root = ' / '.join(sorted(roots)) or 'unattributed'
        conditions = sorted({entry['sink'] for _, _, entry in refs})
        yield row(root, address, 'stock INT41' if stock == b'\xcd\x41' else 'stock UD2', 'guarded',
                  f'baseline ELF:{loc(address)}', f'bytes {stock.hex()} -> {staged.hex()}; '
                  + ' | '.join(conditions), evidence + '; census.tsv rows '
                  + ','.join(str(n) for _, n, _ in refs),
                  'stock-trap-site-observed' if reached else 'static-stock-trap', 'open',
                  'Upstream menu producers (not evidence of failed branch): '
                  + ','.join(map(loc, active)) + '; current path requires checking native replay and trap reach.')


# Rust expression snippets: tokenize quoted strings/comments/brackets so a
# punctuation character in a diagnostic does not end a multiline predicate.
TOKENS = re.compile(r'//[^\n]*|/\*.*?\*/|"(?:\\.|[^"\\])*"|[({\[)}\]]', re.S)


def expression(text, begin):
    depth = 0
    for token in TOKENS.finditer(text, begin, min(begin + 5000, len(text))):
        op = token[0]
        if op in ('(', '[', '{'):
            depth += 1
        elif op in (')', ']', '}'):
            depth -= 1
            if depth <= 0:
                return text[begin:token.end()]
    return text[begin:text.find('\n', begin) if '\n' in text[begin:] else None]


def source_rows(menu, by_bridge):
    definitions = defaultdict(list)
    callers = defaultdict(set)
    files = {}
    for scope in SCOPES:
        for path in sorted((REPO / 'crates' / scope / 'src').rglob('*.rs')):
            source = path.read_text(encoding='utf-8-sig')
            # Unit tests and fixtures are not part of installed runtime.
            match = re.search(r'(?m)^#\[cfg\(test\)\]\s*\n(?:pub\s+)?mod\s', source)
            text = source[:match.start()] if match else source
            functions = [(m.start(), m[1]) for m in FN.finditer(text)]
            files[path] = text, functions
            for i, (start, name) in enumerate(functions):
                definitions[name].append(path)
                end = functions[i + 1][0] if i + 1 < len(functions) else len(text)
                for call in set(CALL.findall(text[start:end])) - {name}:
                    callers[call].add((path, name))

    @lru_cache(maxsize=None)
    def exports(path, function):
        pending = [(path, function, (function,))]
        seen = set()
        found = {}
        while pending:
            file, name, chain = pending.pop(0)
            if (file, name) in seen:
                continue
            seen.add((file, name))
            if name in by_bridge:
                found.setdefault(name, ' -> '.join(reversed(chain)))
                continue
            if len(chain) >= 8:
                continue
            for parent, caller in sorted(callers[name]):
                if len(definitions[name]) == 1 or parent == file:
                    pending.append((parent, caller, (*chain, caller)))
        return found

    for path, (text, functions) in files.items():
        relative = path.relative_to(REPO).as_posix()
        starts = [start for start, _ in functions]
        expressions = {}
        for match in CHECK.finditer(text):
            if text[text.rfind('\n', 0, match.start()) + 1:match.start()].lstrip().startswith('//'):
                continue
            snippet = expression(text, match.end() - 1)
            expressions[match.start()] = (match.group() + snippet[1:], match.end() + len(snippet) - 1)
        starts_expr = sorted(expressions)
        triggers = set(starts_expr)
        for match in KEYWORDS.finditer(text):
            index = bisect_right(starts_expr, match.start()) - 1
            if index >= 0 and match.start() < expressions[starts_expr[index]][1]:
                continue
            offset = text.rfind('\n', 0, match.start()) + 1
            triggers.add(offset)
        for start in sorted(triggers):
            lineno = text.count('\n', 0, start) + 1
            line = text.split('\n', lineno)[lineno-1].strip()
            condition = expressions[start][0] if start in expressions else line
            i = bisect_right(starts, start) - 1
            function = functions[i][1] if i >= 0 else '<module>'
            owner = f'{relative}:{lineno}'
            if line.startswith('//'):
                yield row('unattributed', None, function, 'owner-refusal', owner, condition,
                          'source comment only', 'source-candidate', 'open', 'Reference, not an executable gate.')
                continue
            candidates = exports(path, function)
            mapped = {}
            for bridge, chain in candidates.items():
                for install in by_bridge[bridge]:
                    mapped[install.site] = chain
            if not mapped:
                yield row('unattributed', None, function, 'owner-refusal', owner, condition,
                          'no installed caller established', 'source-candidate', 'open',
                          'Need a qualified Rust call chain to exported bridge (or establish host-only/non-gate).')
            # Keep each confirmed stock cut; collapse broad, unwitnessed lexical
            # fan-out into one auditable source record instead of inflating gates.
            other = []
            for site, chain in sorted(mapped.items()):
                root, evidence, reached = menu.reach(site)
                if not reached:
                    other.append(site)
                    continue
                yield row(root, site, function, 'owner-refusal', owner, condition,
                          evidence, 'source-candidate-stock-cut-observed', 'open',
                          f'Candidate lexical Rust chain {chain}; branch inputs and propagation need verification.')
            if other:
                singleton = other[0] if len(other) == 1 else None
                yield row('unattributed', singleton, function, 'owner-refusal', owner, condition,
                          'no exact stock match at these candidate cuts', 'source-candidate', 'open',
                          'Lexical Rust chains, not qualified call edges; candidate ELF cuts: '
                          + ','.join(map(loc, other)))

    for path in sorted((REPO / 'tools/title-startup/installers').rglob('*.py')):
        relative = path.relative_to(REPO).as_posix()
        for n, line in enumerate(path.read_text(encoding='utf-8-sig').splitlines(), 1):
            if KEYWORDS.search(line):
                yield row('unattributed', None, path.stem, 'guarded', f'{relative}:{n}', line,
                          'installer source only; exact armed traps in static-guard stream', 'source-candidate',
                          'open', 'May be an unarmed branch, comment, or stock-byte anchor; not proof of installation.')


def known_rows(menu, target):
    log = target / 'ps5-menu-r21-r23d.log.err'
    data = log.read_bytes()
    lines = data.decode('utf-16' if data.startswith((b'\xff\xfe', b'\xfe\xff')) else
                        'utf-16-le' if data[1:2] == b'\x00' else 'utf-8', errors='replace').splitlines()
    entries = (
        (0x01A1E599, 'frame:01A1E520', 'finish_written_primary', 'abi/startup_regular_finish_facade.rs:236',
         'unported regular flip, instrumentation or deferred work',
         'Any of PE RVA bytes 0E7CBAAC/0E7CB960/0E3CEB40 or words 0E3C5328/0E3C532C/0E3C5360/0E3CD3D8/0E3CD3DC is nonzero.',
         'g1: snapshot all eight fields immediately before the regular finish guard; separate flip, timing, and deferred work.'),
        (0x01A1E599, 'frame:01A1E520', 'abandoned primary retirement', 'startup_frame_output.rs:608',
         'PresentationProofRequired', 'Abandoned primary records are retained when retirement requires presentation proof.',
         'g1: record lease generation, submit/present status and proof rejected by retirement; observed after the frame-end failure.'),
        (0x019886AF, 'frame:01988680', 'begin_owned_frame', 'startup_output.rs:4704',
         'regular frame owner or title epoch/slot changed',
         'Owner, timing owner, output count or next=(epoch,slot) differs, or primary/commands are already active.',
         'g2: record tuple, title-global epoch/slot and presence of primary/active commands at the comparison; later survey stops may be fallout.'),
        (0x019886AF, 'frame:01988680', 'begin_owned_frame', 'startup_output.rs:4712',
         'previous frame fence unsignalled', 'retire_previous_frame returns false; bridge returns 0 (busy), not -1 (hard error).',
         'g2: correlate requested epoch and fence status with prior submit/present and advancement; transient polling is not a permanent gate.'),
        (0x0252F993, 'row180:064E8D00', 'skylinevice_row180_weathering3_gate', 'sched/startup_row180_weathering3.rs:511',
         'render-configuration interner refused bank slot 0', 'Recipe prevalidation requires interner status 1 before reading publication.',
         'g3: capture slot 0 key fields, alternate namespace identity and interner status at the failing call; survey return 064D68C2 is not the cut.')
    )
    for site, root, function, owner, log_text, condition, witness in entries:
        _, evidence, _ = menu.reach(site)
        hits = [n for n, line in enumerate(lines, 1) if log_text in line]
        refs = ','.join(map(str, hits[:4]))
        yield row(root, site, function, 'owner-refusal', 'crates/skylinevice-arena-host/src/' + owner,
                  condition, f'{evidence}; {log.name}:{refs} ({len(hits)} matching native log lines)',
                  'native-log-observed' if hits else 'static-owner-refusal', 'open', witness)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('target', type=Path, help='shared target with census and original menu-x1 data')
    args = parser.parse_args()
    stage = Stage(args.target.parent)
    menu = Menu(args.target, stage)
    installs = list(installed(stage))
    by_site = {i.site: i for i in installs}
    by_bridge = defaultdict(list)
    for item in installs:
        for bridge in item.bridges:
            by_bridge[bridge].append(item)
    records = list(menu_rows(menu, stage, by_site))
    records.extend(trap_rows(menu, stage, installs))
    records.extend(stock_trap_rows(menu, stage))
    records.extend(source_rows(menu, by_bridge))
    records.extend(known_rows(menu, args.target))
    out = args.target / f'census/r25-gates-{PKG}.tsv'
    tmp = out.with_suffix('.tmp')
    with tmp.open('w', encoding='utf-8', newline='') as stream:
        writer = csv.DictWriter(stream, FIELDS, delimiter='\t', lineterminator='\n')
        writer.writeheader()
        writer.writerows(records)
    tmp.replace(out)
    print(f'baseline sha256={stage.old_sha}; staged sha256={stage.stage_sha}; cuts={len(installs)}')
    print(f'{out}: {len(records)}; {dict(Counter((r["kind"], r["fix_status"]) for r in records))}')
    print('root attribution:', dict(Counter((r['root_kind'], menu.roots[n][1]) for n, r in menu.tree)))
    print('resolved roots:', len(menu.resolved), dict(Counter(v[1].split(';')[0][:40] for v in menu.resolved.values())))
    print('reached_on_menu:', dict(Counter(r['reached_on_menu'] for r in records)))
    print('row types:', dict(Counter(r['observed_or_static'] for r in records)))


if __name__ == '__main__':
    main()
