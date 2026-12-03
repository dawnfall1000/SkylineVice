#!/usr/bin/env python3
"""Count distinct declared source-module edges for H4 against the Wave 0 DAG.

Usage: python tools/restructure/audit_hub_frame.py --census PATH [--base a856ee4]
Requires tree-sitter and tree-sitter-rust. Module and Rust path resolution follows
arch-rust's census.py: explicit imports, qualified paths, and macro token paths
(with comments and strings omitted); not inferred receiver or glob resolution.
"""

import argparse
import collections as C
import csv
import io
import posixpath
import json
from pathlib import Path
import re
import subprocess
import tarfile

from tree_sitter import Language, Parser
import tree_sitter_rust

SRC = 'crates/skylinevice-arena-host/src'
ARENA = 'skylinevice-arena-host'
SCOPE = {
    'frame': {'prim', 'post', 'ui', 'sched'},
    'ui': {'post', 'sched'},
    'post': {'sched'},
    'av': {'arena', 'effects', 'frame', 'post', 'prim', 'ui', 'vkcore'},
}
# New owner declarations established by this patch. The compatibility wrapper
# registered at crate::startup_menu_providers stays in the arena facade.
H4_OWNERS = {
    'startup_arena_regular_composition.rs': 'arena',
    'startup_core_win32.rs': 'core',
    'startup_frame_pacing.rs': 'frame',
    'startup_frame_projection.rs': 'frame',
    'startup_frame_work.rs': 'frame',
    'startup_sched_ambient_upload.rs': 'sched',
    'startup_sched_claim_uimap.rs': 'sched',
    'startup_vk_map_state_keys.rs': 'vkcore',
}


def scan(data):
 p=Parser(Language(tree_sitter_rust.language()))
 def path(*parts): return posixpath.normpath(Path(*parts).as_posix())
 parse={f:p.parse(b) for f,b in data.items()}
 mods={}; items={}; st=[]; ex=[]; edges=C.defaultdict(set); detail=C.defaultdict(set); byfile=C.defaultdict(list); variants=C.defaultdict(list)
 def txt(n): return n.text.decode('utf-8','replace')
 def walk(n):
  yield n
  for c in n.named_children: yield from walk(c)
 def attr_iter(n):
  a=[]
  for c in n.named_children:
   if c.type=='attribute_item': a.append(txt(c)); continue
   if c.type in ('line_comment','block_comment','inner_attribute_item'): continue
   yield a,c
   a=[]
 def add(a,b,k,s=''):
  if a!=b: edges[a,b].add(k); detail[a,b].add(s)
 def reg(m,f,n,md,offset='',active=True):
  variants[m].append(n)
  if m not in mods:
   mods[m]=(f,n,md,offset,active); byfile[f].append(m); items[m]={}
  for attrs,c in attr_iter(n):
   k=c.type
   if k=='mod_item':
    name=txt(c.child_by_field_name('name')); sub=m+'::'+name
    ov=next((v.group(1) for a in attrs if (v:=re.match(r'#\[path\s*=\s*"([^"]+)"',a))),None)
    body=c.child_by_field_name('body'); sf=f; d=Path(f).parent
    if body: rd=Path(md)/name
    else:
     pick=[path( d if not offset else Path(md),ov)] if ov else [path(md,name+'.rs'),path(md,name,'mod.rs')]
     sf=next((z for z in pick if z in data),'')
     if not sf: raise ValueError(f'missing declared module {sub}: {pick}')
     body=parse[sf].root_node; rd=Path(sf).parent if Path(sf).name=='mod.rs' else Path(sf).with_suffix('')
    add(m,sub,'mod-path' if ov else 'mod'); reg(sub,sf,body,rd,sub if sf==f else '',active)
   elif k=='macro_invocation' and txt(c.child_by_field_name('macro'))=='thread_local':
    for name in re.findall(r'\bstatic\s+(\w+)\s*:',txt(c)): items[m][name]='thread_local'
   elif k=='foreign_mod_item':
    for z in walk(c):
     if z.type=='function_signature_item': items[m][txt(z.child_by_field_name('name'))]='foreign'
   elif (nd:=c.child_by_field_name('name')) is not None:
    name=txt(nd); items[m][name]=k
    if any(re.search(r'\b(no_mangle|export_name)\b',a) for a in attrs):
     x=next((v.group(1) for a in attrs if (v:=re.search(r'export_name\s*=\s*"([^"]+)"',a))),name)
     abi=re.search(r'extern\s*(?:"([^"]+)"\s*)?fn',txt(c)); abi=(abi.group(1) or 'C') if abi else ('DATA' if k=='static_item' else 'Rust/other')
     end=c.child_by_field_name('body'); sig=txt(c) if not end and k!='static_item' else (c.text[:end.start_byte-c.start_byte].decode() if end else txt(c).split('=')[0]); ex.append((m,f,c.start_point.row+1,x,abi,' '.join(sig.split()),' '.join(attrs),active))
 def usepaths(n,base=()):
  k=n.type
  if k=='scoped_use_list':
   return usepaths(n.child_by_field_name('list'),base+tuple(txt(n.child_by_field_name('path')).split('::')))
  if k=='use_list': return [(p,a) for c in n.named_children if c.type not in ('line_comment','block_comment') for p,a in usepaths(c,base)]
  if k=='use_as_clause': return [(base+tuple(txt(n.child_by_field_name('path')).split('::')),txt(n.child_by_field_name('alias')))]
  parts=tuple(re.sub(r'\s+','',txt(n)).split('::'))
  return [(base+parts,base[-1] if base and parts==('self',) else parts[-1])]
 alias=C.defaultdict(dict)
 for m,ns in variants.items():
  for attrs,c in (pair for n in ns for pair in attr_iter(n)):
   if c.type=='use_declaration': alias[m].update((a,v) for v,a in usepaths(c.child_by_field_name('argument')) if a!='*')
 def resolve(m,p,seen=frozenset()):
  p=tuple(p)
  if not p: return None
  if p[0]=='crate': here='crate'; p=p[1:]
  elif p[0] in ('self','super'):
   here=m
   while p and p[0] in ('self','super'):
    if p[0]=='super': here=here.rpartition('::')[0]
    p=p[1:]
  else: here=m
  if not p or p==('*',): return (here,'') if here in mods else None
  head=p[0]; kid=here+'::'+head
  if kid in mods: return resolve(kid,('self',*p[1:]),seen)
  if head in items.get(here,{}): return here,head
  if head in alias[here] and (here,head) not in seen and alias[here][head]!=p:
   return resolve(here,alias[here][head]+p[1:],seen|{(here,head)}) or (here,head)
  return (here,head) if p[0]!='*' and here in mods and (p[0] in items[here] or p[0] in alias[here]) else None
 def visit(m,n):
  k=n.type
  if k=='mod_item':return
  if k=='use_declaration':
   for v,_ in usepaths(n.child_by_field_name('argument')): ref(m,v,'use')
   return
  if k in ('scoped_identifier','scoped_type_identifier') and n.parent and n.parent.type not in ('scoped_identifier','scoped_type_identifier'):
   s=re.sub(r'\s+','',txt(n));
   if re.fullmatch(r'(?:[\w]+::)+[\w]+',s):ref(m,tuple(s.split('::')),'qualified')
  if k=='macro_invocation':
   # Match token-tree qualified paths, excluding comments and strings.
   tt=next((c for c in n.named_children if c.type=='token_tree'),None)
   if tt:
    for tree in (z for z in walk(tt) if z.type=='token_tree'):
     toks=[txt(c) if c.type in ('identifier','crate','super','self','::','type_identifier') else ' ' for c in tree.children if c.type not in ('line_comment','block_comment')]
     for match in re.finditer(r'(?<!\w)(?:(?:crate|super|self|[A-Za-z_]\w*)::)+[A-Za-z_]\w*',''.join(toks)):
      ref(m,tuple(match.group().split('::')),'macro-path')
  for c in n.named_children:visit(m,c)
 def ref(m,v,k):
  r=resolve(m,v)
  if r: add(m,r[0],k,r[1]);


 reg('crate', 'lib.rs', parse['lib.rs'].root_node, Path('.'))
 for m, ns in variants.items():
  for n in ns: visit(m,n)
 return mods, edges, {(row[3], row[4], row[5]) for row in ex}


def package(owner):
    return ARENA if owner == 'arena' else 'sv-' + owner


def main():
    ap = argparse.ArgumentParser(description='Wave 1 frame/ui/post/av forbidden-edge audit on the crates/ layout')
    ap.add_argument('--policy', required=True, type=Path)
    ap.add_argument('--base', default=None, help='git rev for before (default: worktree only)')
    ap.add_argument('--detail', action='store_true')
    args = ap.parse_args()
    root = Path(__file__).resolve().parents[2]
    policy = json.loads(args.policy.read_text(encoding='utf-8'))
    def run(data):
        mods, edges, exports = scan(data)
        def owner(m):
            f = mods[m][0]
            return f.split('/')[0] if '/' in f else 'arena'
        out = set()
        for (a, b), kinds in edges.items():
            if not kinds - {'mod', 'mod-path'}: continue
            s, d = owner(a), owner(b)
            if d in SCOPE.get(s, ()) and package(d) not in policy[package(s)]:
                out.add((s, d, a, b))
        return out, exports
    sets = []
    if args.base:
        arc = subprocess.check_output(['git', 'archive', args.base, SRC], cwd=root)
        with tarfile.open(fileobj=io.BytesIO(arc)) as tar:
            old = {m.name.removeprefix(SRC + '/'): tar.extractfile(m).read() for m in tar if m.isfile() and m.name.endswith('.rs')}
        sets.append(('before', run(old)))
    new = {p.relative_to(root / SRC).as_posix(): p.read_bytes() for p in (root / SRC).rglob('*.rs')}
    sets.append(('after', run(new)))
    for name, (rows, ex) in sets:
        print(name, len(rows), 'ABI decls', len(ex))
        for a in SCOPE:
            for b in sorted(SCOPE[a]):
                n = sum(r[:2] == (a, b) for r in rows)
                if n: print('  ', a, '->', b, n)
        if args.detail:
            for r in sorted(rows): print('\t'.join(r))


if __name__ == '__main__':
    main()
