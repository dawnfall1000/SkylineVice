#!/usr/bin/env python3
"""Wave 0+ physical stream subset of arch-hub-leaf-edges.py.

Usage: py -3.12 -B tools/restructure/arch_w1_stream_edges.py ROOT [REV]
Modules of extracted crates (sv-core, sv-vkcore, sv-effects, sv-av, sv-quality, sv-stream-bridge) count as their system.

Counts unique (source file, target owner) edges; includes #[path] splices.
Parents of stream's nested modules are stream, except the three known Wave 0
startup_output children. Their sole non-test `super::` is to another stream
module (texture_io -> stream_scratch); top-level ambient parent access fails.
"""
from pathlib import Path, PurePosixPath
from collections import defaultdict
import posixpath
import re
import subprocess
import sys

root = Path(sys.argv[1])
rev = sys.argv[2] if len(sys.argv) > 2 else None
prefix = 'crates/skylinevice-arena-host/src/'

def git(*args):
    return subprocess.check_output(['git', '-C', str(root), *args], encoding='utf-8')

if rev:
    names = [name.removeprefix(prefix) for name in git('ls-tree', '-r', '--name-only', rev, '--', prefix).splitlines() if name.endswith('.rs')]
else:
    names = [path.relative_to(root / prefix).as_posix() for path in (root / prefix).rglob('*.rs')]

# Wave 2: the stream owner is crates/sv-stream-bridge/src; audit it under the `stream/` prefix.
bridge = 'crates/sv-stream-bridge/src/'
if rev:
    bridge_names = [n.removeprefix(bridge) for n in git('ls-tree', '-r', '--name-only', rev, '--', bridge).splitlines() if n.endswith('.rs')]
else:
    bridge_names = [p.relative_to(root / bridge).as_posix() for p in (root / bridge).rglob('*.rs')] if (root / bridge).is_dir() else []
names += ['stream/' + n for n in bridge_names if n != 'lib.rs']
stream_in_crate = {'stream/' + n for n in bridge_names}

def read(name):
    base = bridge if name in stream_in_crate else prefix
    rel = name.removeprefix('stream/') if name in stream_in_crate else name
    return git('show', f'{rev}:{base}{rel}') if rev else (root / base / rel).read_text(encoding='utf-8')

systems = defaultdict(set)
for name in names:
    path = PurePosixPath(name)
    systems[path.stem].add(path.parts[0] if len(path.parts) > 1 else 'arena')
# Extracted crates re-exported at the arena root keep their system owner.
for crate, system in (('sv-core', 'core'), ('sv-vkcore', 'vkcore'), ('sv-effects', 'effects'),
                      ('sv-av', 'av'), ('sv-quality', 'quality'), ('sv-stream-bridge', 'stream')):
    crate_src = f'crates/{crate}/src/'
    if rev:
        crate_names = [n.removeprefix(crate_src) for n in git('ls-tree', '-r', '--name-only', rev, '--', crate_src).splitlines()]
    else:
        crate_names = [p.relative_to(root / crate_src).as_posix() for p in (root / crate_src).rglob('*.rs')] if (root / crate_src).is_dir() else []
    for n in crate_names:
        if n.endswith('.rs') and n != 'lib.rs':
            systems[PurePosixPath(n).stem].add(system)

allowed = {'stream', 'core', 'vkcore'}  # native-streaming is external to this Rust crate
edges = set()
for name in sorted(p for p in names if p.startswith('stream/')):
    src = read(name)
    code = '\n'.join(line for line in src.splitlines() if not line.lstrip().startswith('//'))
    for t in re.findall(r'\bcrate::(\w+)', code):
        if systems[t] - allowed or not systems[t]:
            edges.add((name, t, '/'.join(sorted(systems[t])) or 'unknown'))
    for items in re.findall(r'\bcrate::\{([^{}]*?)\}', code, re.S):
        for item in items.split(','):
            if item.strip():
                t = item.strip().split()[0]
                if systems[t] - allowed or not systems[t]:
                    edges.add((name, t, '/'.join(sorted(systems[t])) or 'unknown'))
    for p in re.findall(r'#\[path\s*=\s*"([^"]+)"\]', code):
        p = posixpath.normpath(posixpath.join(posixpath.dirname(name), p))
        sysname = p.split('/', 1)[0]
        if sysname not in allowed:
            edges.add((name, p, sysname))
    # Reject parent links from files mounted directly under the former hub;
    # tests' use super::* and the explicit stream sibling are local.
    if rev and name in {'stream/startup_header_reads.rs', 'stream/startup_stream_scratch.rs', 'stream/startup_texture_io.rs'}:
        for t in re.findall(r'\bsuper::(\w+)', code):
            if t != 'startup_stream_scratch':
                edges.add((name, t, 'arena'))
print(f'{rev or "working tree"}: {len(edges)} forbidden stream edges')
for edge in sorted(edges):
    print(*edge, sep='\t')
if not rev and edges:
    sys.exit(1)
