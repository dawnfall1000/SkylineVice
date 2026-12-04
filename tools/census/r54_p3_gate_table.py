"""r54-p3 gate table for the 050DB320 closure (reads p3_closure.py output dirs; no IDA).

py -3 tools/census/r54_p3_gate_table.py <wk-dir> <out.tsv>
<wk-dir> holds closure/ (root 050DB320), closure-050DFC70/, closure-0082EF80/, closure-0821D3D0/.
"""
import csv
import sys
from pathlib import Path

wk, out = Path(sys.argv[1]), Path(sys.argv[2])
COLS = ('pkg root site_elf function kind owner condition stock_evidence observed_or_static fix_status note '
        'reached_on_menu').split()
PKG = 'p3'
ROOT = 'lifecycle 050DB320 (0449D29E) closure'
rows = []


def add(site, fn, kind, owner, cond, ev, obs, st, note, reached='yes', pkg=PKG, root=ROOT):
    rows.append(dict(pkg=pkg, root=root, site_elf=site, function=fn, kind=kind, owner=owner, condition=cond,
                     stock_evidence=ev, observed_or_static=obs, fix_status=st, note=note, reached_on_menu=reached))


# 1. the w3 input row, re-judged under its own pkg/site so the merge supersedes it
add('0x0449D29E', 'sub_50DB320', 'cpu-init', 'stock CPU (our host-backed startup arena as TLS allocator)',
    'none (unconditional on the post-group CPU tail)',
    'direct closure is 22 functions, not 329: seeds the flat hash map AEFB8B0 with 191 (u32 hash,id) pairs and registers the task record {0,050DF3C0,0}; no AGC/VideoOut/Ampr import, no census sink',
    'static', 'closed',
    'The 357 figure in the w3 row is not this closure. All indirect sites are the TLS allocator virtuals (rows below). Console half of the registered handler 050DF3C0 is a separate witness row.',
    pkg='w3', root='lifecycle 0449C70B->menu')

# 2. sites in the 050DB320 root closure
for r in csv.DictReader(open(wk / 'closure' / 'sites.tsv', encoding='utf8'), delimiter='\t'):
    method, conf = r['method'], r['confidence']
    if method == 'family-vtables':
        st, note = 'closed', ('allocator virtual %s; %d candidate targets in the allocator vtable family A3D8728..A3DA828 '
                              '(inference: constructor vptr stores at 80 sites, MainHeapAllocateSlot A3D90C8); closure of all targets has no sink and imports only libkernel sync/guard calls'
                              % (r['slot'], int(r['ncand'])))
    elif method == 'const':
        st, note = 'closed', 'constant target'
    elif method == 'unmodelled:switch-jmp':
        st, note = 'closed', 'intra-function dispatch (switch or tail jump) inside an allocator method; no new function target'
    else:
        st, note = 'closed', ('cold block of an allocator method delegating to the parent allocator\'s same-slot virtual '
                              '(call rax/rcx/rdx loaded two instructions earlier from [vptr+slot]); targets are the family slot targets of this table')
    add('0x' + r['site'], 'sub_' + r['function'].lstrip('0'), 'indirect-' + r['kind'], 'stock CPU allocator',
        'allocator selection: TLS [FS:0]-0x140, else RendererTailFallbackAllocator (copy of E7911B0[0])',
        'no console reach in closure of candidates', 'static', st, note)

# 3. registration of the task record
add('0x050DB332', 'sub_50DB320', 'callback-registration', 'stock CPU task record table E5402B0/E5402A8',
    'every call of 050DB320', 'record {0,050DF3C0,0} stored at E5402B0[count++]; consumer 089F5920 (obj==0 -> call [rec+8](entry+0x10)), producer 089F91F0',
    'static', 'closed', 'The registration is CPU memory only. The handler is a task-ring callback (separate rows).')
add('0x089FAA9B', 'sub_89F91F0', 'task-ring-producer', 'stock CPU', 'per record with non-null handler, under the producer arm gates at 089FAAAA/089FAAB8',
    'ring entry (64 bytes, record index at +0x35) pushed for every registered record', 'static', 'witness',
    'Witness: breakpoint PE RVA 0x50EF3C0 (050DF3C0) hit count and the first entry payload at 089F5EA5 (rsi = entry+0x10). Live value: hits of 050DF3C0 during the menu window and [[rdi+0x20]+0x48] byte +0x30.',
    reached='unknown')

# 4. handler and continuations
add('0x050DF49C', 'sub_50DF3C0', 'callable-post', 'stock CPU', 'camera-like object [[rdi+0x20]+0x48] byte +0x30 == 4 (050DF3FD) and [rdi+0x30]!=0 (050DF4A1)',
    'posts {ctx,050DFC70,04506210,NullVirtual_ret} through 0082EF80(4,..) (queue 4)', 'static', 'closed',
    'Continuation 050DFC70 closure is 4 functions (003D79C0 lookup plus one virtual): no sink, no console import.')
add('0x050DFA1C', 'sub_50DF3C0', 'callable-post', 'stock CPU', 'later arm of 050DF3C0 (after [rbx+0x38] scale and CameraProjectionOriginScaleVector setup)',
    'posts {ctx,050DFB80,04506210,NullVirtual_ret}; 050DFB80 builds a 0x1A0-byte view object (0324E180) and calls 030D8380', 'static', 'witness',
    'Static may-reach: 050DFB80 -> 030D8380 -> 030D8870 -> 05425700 -> 01581A10 -> 01582E40 -> 01583BC0 -> 05DFC780 -> 05DFEB50 -> 019654B0 -> 01963F50 EvaluateRetailCameraAgainstTlsActive -> 011F7180 RolloverRendererCommandContext (first census sink, 9 hops; 36 census sinks inside a 17k-function over-approximation). Rollover is an existing owned gate (r28-u2 rows). Live value: hit count of 050DFB80 (PE RVA 0x50EFB80) on the menu path.',
    reached='unknown')
for d, fn in (('closure-0082EF80', 'sub_82EF80'), ('closure-050DFC70', 'sub_50DFC70'), ('closure-0821D3D0', 'sub_821D3D0')):
    p = wk / d / 'sites.tsv'
    if not p.exists():
        continue
    for r in csv.DictReader(open(p, encoding='utf8'), delimiter='\t'):
        if r['function'] not in ('0082EF80', '050DFC70', '0821D3D0'):
            continue
        if r['function'] == '0082EF80':
            note = 'posted callable invoke / per-thread ring hooks of PostCallableToThreadTaskQueue: targets are the posted callable (050DFB80, 050DFC70, 04506210) or the per-thread wake slot; CPU queue only'
        elif r['function'] == '050DFC70':
            note = 'virtual call on the object returned by 003D79C0; CPU only, closure has no sink'
        else:
            note = 'direct callee of 050DF3C0 (closure 23 functions, no sink, no console import)'
        add('0x' + r['site'], 'sub_' + r['function'].lstrip('0'), 'indirect-' + r['kind'], 'stock CPU', 'see note',
            'no console reach found', 'static', 'closed', note)

with open(out, 'w', encoding='utf8', newline='\n') as fh:
    fh.write('\t'.join(COLS) + '\n')
    for r in rows:
        fh.write('\t'.join(str(r[c]).replace('\t', ' ').replace('\n', ' ') for c in COLS) + '\n')
print(len(rows), 'rows')
