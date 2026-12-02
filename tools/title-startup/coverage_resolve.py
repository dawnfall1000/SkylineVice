"""Resolve a svcov (DynamoRIO) capture to retail ELF VAs for the PS5 census.

  py -3.12 tools/title-startup/coverage_resolve.py sites   [--out FILE]
      Write the main-module RVAs (ELF VA + 0x10000) of target/census/unresolved_indirect.tsv,
      one hex RVA per line, for the client's -sites option.
  py -3.12 tools/title-startup/coverage_resolve.py resolve LOG_GLOB [--no-join]
      Read svcov logs (records: H header, M module, B rva size, I site_rva target_abs), write
      target/census/observed_indirect.tsv (site, target, kind, module, offset) and
      target/census/observed_producers.tsv, then re-run census_join.py.

ELF VA = staged PE RVA - 0x10000 (RVA = address - image base). Blocks are translation-time
records (DR builds a block when it is about to run), so "executed" means "entered at least once".
An unresolved site that was instrumented but has no I record did not execute through that
instruction during the capture; this is reported, never inferred to be a target.
"""
import argparse
import bisect
import csv
import glob
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
BIAS = 0x10000


def read_tsv(path):
    with open(path, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f, delimiter='\t'))


def write_tsv(path, fields, rows):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + '.tmp')
    with open(tmp, 'w', encoding='utf-8', newline='') as f:
        w = csv.writer(f, delimiter='\t', lineterminator='\n')
        w.writerow(fields)
        w.writerows(rows)
    tmp.replace(path)


def hx(v):
    return f'{v:08X}'


EXC = []  # exception records (svcov 'X' lines), in log order


def parse_logs(paths, app):
    blocks, pairs, mods, headers = [], set(), [], []
    EXC.clear()
    for p in paths:
        with open(p, encoding='utf-8', errors='replace') as f:
            lines = f.read().splitlines()
        if not lines or not lines[0].startswith('H '):
            continue
        hdr = dict(kv.split('=', 1) for kv in lines[0][2:].split())
        if app and hdr.get('main', '').lower() != app.lower():
            continue
        headers.append((p, hdr))
        for ln in lines[1:]:
            t = ln.split()
            if not t:
                continue
            try:
                if t[0] == 'B' and len(t) == 3:
                    blocks.append((int(t[1], 16), int(t[2], 16)))
                elif t[0] == 'I' and len(t) == 3:
                    pairs.add((int(t[1], 16), int(t[2], 16)))
                elif t[0] == 'X' and len(t) == 8:
                    EXC.append(dict(code=int(t[1], 16), rip=int(t[2], 16), rva=int(t[3], 16), addr=int(t[4], 16),
                                    access=int(t[5], 16), rsp=int(t[6], 16), main=t[7] == '1'))
                elif t[0] == 'M' and len(t) >= 4:
                    mods.append((int(t[1], 16), int(t[2], 16), ' '.join(t[3:])))
            except ValueError:
                continue  # truncated last line of a killed process
    return blocks, pairs, mods, headers


def merge_intervals(blocks):
    merged = []
    for s, n in sorted(blocks):
        if merged and s <= merged[-1][1]:
            merged[-1][1] = max(merged[-1][1], s + n)
        else:
            merged.append([s, s + n])
    return merged


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest='cmd', required=True)
    for name in ('sites', 'resolve'):
        p = sub.add_parser(name)
        p.add_argument('--census-dir', type=Path, default=REPO / 'target/census')
        p.add_argument('--unresolved', type=Path, default=None)
        p.add_argument('--bias', type=lambda x: int(x, 0), default=BIAS, help='RVA - ELF VA (default 0x10000)')
        if name == 'sites':
            p.add_argument('--out', type=Path, default=None)
        else:
            p.add_argument('logs', nargs='+', help='svcov log files or globs (svcov.log.<pid>)')
            p.add_argument('--app', default='retail.exe', help='main module name recorded in the header')
            p.add_argument('--census', type=Path, default=None, help='census.tsv (producer rows)')
            p.add_argument('--no-join', action='store_true')
            p.add_argument('--join-python', nargs='+', default=['py', '-3.12'])
    a = ap.parse_args()
    cdir = a.census_dir
    unresolved = a.unresolved or cdir / 'unresolved_indirect.tsv'
    urows = read_tsv(unresolved)
    usites = sorted({int(r['site'], 16) for r in urows})

    if a.cmd == 'sites':
        out = a.out or cdir / 'coverage-sites.txt'
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_text(''.join(f'{v + a.bias:X}\n' for v in usites), encoding='ascii')
        print(f'{len(usites)} unresolved sites -> {out}')
        return 0

    paths = sorted({p for g in a.logs for p in glob.glob(g)})
    blocks, pairs, mods, headers = parse_logs(paths, a.app)
    if not headers:
        print(f'no svcov log with main={a.app} in {paths}', file=sys.stderr)
        return 2
    base = int(headers[0][1]['base'], 16)
    size = int(headers[0][1]['size'], 16)
    mods_sorted = sorted(set(mods))
    mstarts = [m[0] for m in mods_sorted]

    def locate(addr):
        if base <= addr < base + size:
            return 'main', a.app, addr - base
        i = bisect.bisect_right(mstarts, addr) - 1
        if i >= 0 and addr < mods_sorted[i][0] + mods_sorted[i][1]:
            return 'external', mods_sorted[i][2], addr - mods_sorted[i][0]
        return 'unknown', '', addr

    obs_rows, per_site = [], defaultdict(set)
    for site_rva, tgt in sorted(pairs):
        kind, mod, off = locate(tgt)
        site = site_rva - a.bias
        if kind == 'main':
            target = hx(off - a.bias)
        else:
            target = f'{mod}+0x{off:X}' if kind == 'external' else f'abs:0x{tgt:X}'
        obs_rows.append((hx(site), target, kind, mod, f'0x{off:X}'))
        per_site[site].add(target)
    write_tsv(cdir / 'observed_indirect.tsv', ['site', 'target', 'kind', 'module', 'module_offset'], obs_rows)

    merged = merge_intervals(blocks)
    mstart = [m[0] for m in merged]

    def executed(rva):
        i = bisect.bisect_right(mstart, rva) - 1
        return i >= 0 and rva < merged[i][1]

    census = read_tsv(a.census or cdir / 'census.tsv')
    prows, nexec, seen = [], 0, set()
    for r in census:
        try:
            v = int(r['producer_va'], 16)
        except ValueError:
            continue
        if v in seen:
            continue
        seen.add(v)
        ex = executed(v + a.bias)
        nexec += ex
        prows.append((hx(v), int(ex), 1 if ex else 0, r.get('shard', ''), r.get('sink', '')))
    write_tsv(cdir / 'observed_producers.tsv', ['producer_va', 'executed', 'blocks', 'shard', 'sink'], prows)

    inst_exec = [s for s in usites if executed(s + a.bias)]
    observed = [s for s in usites if s in per_site]
    multi = sum(1 for s in per_site.values() if len(s) > 1)
    print(f'logs={len(paths)} blocks={len(blocks)} indirect_pairs={len(pairs)}')
    print(f'exceptions logged={len(EXC)} (delivered to the app; the last one is the stop only if the process then ended)')
    for e in EXC[-3:]:
        where = f'ELF VA 0x{e["rva"] - a.bias:X} (RVA 0x{e["rva"]:X})' if e['main'] and e['rva'] >= a.bias else f'RVA 0x{e["rva"]:X}' if e['main'] else f'outside {a.app} abs 0x{e["rip"]:X}'
        print(f'  last exception: code=0x{e["code"]:08X} {where} fault_addr=0x{e["addr"]:X} access={e["access"]} rsp=0x{e["rsp"]:X}')
    print(f'unresolved sites: total={len(usites)} block-executed={len(inst_exec)} target-observed={len(observed)} '
          f'multi-target={multi} executed-without-target={len(set(inst_exec) - set(observed))}')
    print(f'producers: total={len(prows)} executed={nexec} not-executed={len(prows) - nexec}')
    if a.no_join:
        return 0
    cmd = [*a.join_python, str(REPO / 'tools/title-startup/census_join.py'), '--census-dir', str(cdir)]
    print('+', ' '.join(cmd))
    return subprocess.call(cmd)


if __name__ == '__main__':
    raise SystemExit(main())
