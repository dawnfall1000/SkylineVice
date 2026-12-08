"""Build the r108 IDA manifest from unapplied queues, handoff queues, orchestrator findings and the symbol table.
Writes manifest.json, manifest-sources.tsv and manifest-rejected.tsv in the work dir."""
import sys, os, json, csv, re, collections, hashlib
sys.path.insert(0, os.path.dirname(__file__))
from common import *

ELF_SHA = '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
elf = Elf()
assert hashlib.sha256(elf.data).hexdigest() == ELF_SHA
names_file = load_names_file()
db = load_db()
T = R + 'target/'

reqs = []   # (va, name, comment, source, expected_hex, priority)
rejected = []


def va_of(x):
    if isinstance(x, int):
        return x
    x = str(x).strip()
    return int(x, 16)


def add(va, name, comment, source, expected='', prio=5):
    name = (name or '').strip()
    if name.startswith('inline:') or ' ' in name:
        comment = (name + '. ' + (comment or '')).strip()
        name = ''
    comment = re.sub(r'\s+', ' ', (comment or '').strip())
    if len(comment) > 260:  # keep IDA repeatable comments concise; the full text stays in the source queue
        comment = comment[:257].rstrip() + '...'
    reqs.append(dict(va=va_of(va), name=name, comment=comment, source=source, expected=(expected or '').strip().lower(), prio=prio))


# 1. r108 handoff/orchestrator queue (highest priority)
for d in json.load(open(W + 'ida-queue-r108-handoffs.json', encoding='utf-8')):
    add(d['va'], d['name'], d['comment'], d['src'], '', 0)

# r77 loadscreen and movieframe handoff tables (transcribed; source = handoff file)
LOAD = [
    ('0AF92AD8', 'g_RetailTimelineCurrentMode', 'Timeline mode byte block AF92AD8: current, requested, pending, entry_selection, playlist_selection, event_ready, data_ready, clock_ready.'),
    ('0AFB1B10', 'g_RetailTimelineModeOwnerAlias', '030212C5 publishes AF08880+8A178; writers access +E1/E2/E3/+E5/+E6 through this alias.'),
    ('0AF92AD9', 'g_RetailTimelineRequestedMode', 'CAS request writers then publish pending; 027520BD exchanges pending.'),
    ('0AF92ADA', 'g_RetailTimelineModePending', 'Pending byte; 027520BD exchanges it to zero.'),
    ('0AF92ADB', 'g_RetailTimelineEntrySelection', '+3 set by entry writers; 02752342 copies to +4.'),
    ('0AF92ADC', 'g_RetailTimelinePlaylistSelection', '+4; 05355983 clears it for single movie.'),
    ('0AF92ADD', 'g_RetailTimelineEventReady', 'Published at 0528DDB9; playlist draw checks event/data/clock.'),
    ('0AF92ADE', 'g_RetailTimelineDataReady', 'Published at 053556F8.'),
    ('0AF92ADF', 'g_RetailTimelineClockReady', 'Published at 02752279.'),
    ('0449B244', 'RequestTimelineSuppressionAfterEvent38', 'CAS 1->2; pending published iff exchange succeeds. r78a writer unobserved.'),
    ('051C8085', 'RequestTimelineSuppressionOnOverlayEnter', 'CAS 1->2; pending published iff exchange succeeds.'),
    ('02752470', 'ResetRetailTimelineMode', 'Reset also owns two definition holders and playlist table CPU memory.'),
    ('027525C0', 'RestoreRetailTimelineSettings', 'Restores five CPU setting values.'),
    ('02752E60', 'CloseRetailTimelineMovieController', 'Forces controller-local teardown state 2 when nonnull; null returns immediately (02752E6A reads AF92A60).'),
    ('01C8F6B6', 'DetachRetailUiMovieInstanceIfClosing', 'Branch for controller +D0=2 inside 01C8EA40.'),
    ('02753240', 'DisposeRetailUiMovieControllerStrongRef', '02637F90 publishes holder vptr; slot +10 finishes and frees the 0x1100 controller.'),
    ('0A2CCC80', 'RetailUiMovieControllerRefBlockVtable', 'Slots 02753240 (strong) / 003A4C70 (weak, frees 24-byte holder).'),
    ('02752570', 'StopRetailTimelineAudio', 'Voice handle stop plus separate CD2AF50 audio graph.'),
    ('00E66EE0', 'ResolveRetailAudioVoiceHandle', 'Generation, 4-bit bank, 11-bit slot in DD42BD0.'),
    ('0494A0C0', 'RequestRetailAudioVoiceStop', 'CPU audio command leaf: sets stop state, invalidates the voice generation.'),
    ('0CD2AF50', 'g_RetailTimelineAudioGraph', 'CD2AD40+0x210 passed to 03ACA790 -> 01AD2630, key 0x9A8F7310, bank type 3.'),
    ('0113ED50', 'PublishRetailTimelineAudioGraph', 'Resolves graph key 0x9A8F7310 (bank type 3) and publishes it.'),
    ('01AC4420', 'StopRetailPooledAudioGraph', 'Drains child tables and audio refs.'),
    ('01AC4508', 'StopRetailAudioGraphVirtualChild', '+0x1D8 child vt+0x48; target for the live receiver not proven.'),
    ('05249300', 'PrepareRetailTimelinePlaylist', 'Gated playlist preparation (not a native retirement claim).'),
    ('05249A60', 'PrepareReadyRetailTimelinePresentation', 'Gated presentation setup.'),
    ('05249270', 'HandleRetailTimelineClockReady', 'Clock follow-up path.'),
    ('0275217C', 'LoadPendingRetailTimelineMode', 'Stock request load on the nonzero exchanged-pending edge.'),
]
for va, n, c in LOAD:
    add(va, n, c, 'r77-loadscreen/handoff', '', 1)
MOVIE = [
    ('0184DAF0', '', 'Frame texture owner (called with bank entry+8): publishes backing at 0184DE0A (entry+0x48) and view at 0184DE47 (bit 9 of word +0x6D selects +0x28 if set, +0x2C if clear).'),
    ('0184FD00', 'ReleaseRetailFrameTextureOwner', 'Flag 0x40 alias-only path vs normal view -> backing -> handle release.'),
    ('004F6CE0', 'MapRetailBinkDecoderPlaneRing', 'Maps each active plane slot, writes address/pitch into the guest layout (movie+0x58).'),
    ('004F6F15', '', 'Call 044764F0: registers movie+0x58 at HBINK+0xB0.'),
    ('004F6A80', 'StartRetailBinkDecodeAsync', 'Async decode start (04478090 checks, 044923A0 work, 0447B980 tokens).'),
    ('004F6920', 'WaitRetailBinkDecodeAsync', 'Waits via 0447C0D0, clears completed job flags before 044783F0.'),
    ('044783F0', 'FinishRetailBinkDecode', 'Sync (04478DA9) and async callers; optional seam fix, ring advance, timing/audio, then completed frame number.'),
    ('0447862E', 'PublishRetailBinkCompletedFrameNumber', 'Writes HBINK+0x10 before clearing processing at 0447863A.'),
    ('02D20AC0', 'DrawRetailBinkMovieToSelectedTarget', 'Offscreen Bink plane pass into the selected target (callers 011F7C30 job, 0385598A, 051D918A); 089E0AB0 at 02D20C4A.'),
]
for va, n, c in MOVIE:
    add(va, n, c, 'r77-movieframe/handoff', '', 1)

# 2. unapplied queue files
QFILES = []


def qjson(path, prio):
    QFILES.append(path)
    d = json.load(open(T + path, encoding='utf-8'))
    items = d
    if isinstance(d, dict):
        items = d.get('items') or d.get('entries') or d.get('names') or []
        items = list(items) + list(d.get('comments') or [])
    for it in items:
        va = it.get('va', it.get('elf_va', it.get('ea')))
        name = it.get('name', '')
        com = it.get('comment') or it.get('evidence') or ''
        if it.get('limit'):
            com = (com + ' Limit: ' + it['limit']).strip()
        exp = it.get('expected_bytes') or it.get('expected_elf_head_hex') or it.get('expected_hex') or it.get('bytes') or ''
        add(va, name, com, path, exp, prio)


def qtsv(path, prio):
    QFILES.append(path)
    for it in csv.DictReader(open(T + path, encoding='utf-8'), delimiter='\t'):
        va = it.get('va') or it.get('elf_va') or it.get('ea')
        add(va, it.get('name', ''), it.get('comment', ''), path, it.get('expected_hex', ''), prio)


qjson('wk-r94-content/ida-queue-r94-rawimage.json', 2)
qjson('wk-r94-content/ida-queue-r94b-content.json', 2)
qjson('wk-r94-content/ida-queue-r94-content.json', 2)
qjson('ida-queue-r77-binkui.json', 2)
qtsv('wk-r77-shaderinst/ida-queue.tsv', 2)
qtsv('wk-r77-agccells/ida-queue.tsv', 3)
qtsv('wk-r77-dwd/ida-queue.tsv', 3)
qtsv('wk-r77-frameseq/ida-queue.tsv', 3)
qjson('wk-r77-sampler/ida-queue-r77-sampler.json', 3)
qjson('wk-r58-tiled/ida-queue-r58-tiled.json', 4)
qjson('ida-queue-r57-n2.json', 4)
qjson('ida-queue-r57-terrain.json', 4)
qjson('r57-inputs/r57-a4-ida-queue.json', 4)
qjson('ida-queue-r21-p15.json', 4)
qjson('ida-queue-r21-p11.json', 4)
qjson('ida-queue-r21-p7.json', 4)

# 3. symbol table role names
SYM_AUTO = re.compile(r'(Witness|Anchor|\d+$|[0-9A-Fa-f]{6,8}(?![a-z])|_[0-9A-F]{4,}|Census|^Arena|^Survey|(Site|Cut|Bool|Void|Pointer|Near|End)$|^Row1\d\dPhG)')
sym_skipped = 0
for r in load_symtab():
    va = int(r['va'], 16)
    if va in names_file:
        continue
    if SYM_AUTO.search(r['name']):
        sym_skipped += 1
        continue
    ev = r['evidence'].replace('tools/title-startup/installers/', '').replace('crates/', '')
    ev = ev[:160]
    add(va, r['name'], 'symtab: ' + ev, 'symtab', r['stock_bytes'], 6)

# 4. group, anchor-verify
byva = collections.defaultdict(list)
for q in reqs:
    byva[q['va']].append(q)

rows = []
for va in sorted(byva):
    qs = sorted(byva[va], key=lambda q: q['prio'])
    kind, off, avail = elf.locate(va)
    row = dict(va='%08X' % va)
    bad = None
    exps = [q['expected'] for q in qs if q['expected'] and re.fullmatch(r'[0-9a-f]+', q['expected'])]
    if kind == 'file':
        stock = elf.data[off:off + min(avail, 16)]
        for e in exps:
            got = elf.data[off:off + len(e) // 2].hex()
            if got != e:
                bad = 'expected %s != ELF %s' % (e, got)
                break
        n = max([len(e) // 2 for e in exps] + [8])
        row.update(kind='file', offset=off, stock=elf.data[off:off + min(n, avail)].hex())
    elif kind == 'bss':
        if exps:
            bad = 'expected bytes given for a zero-fill VA'
        row.update(kind='bss', size=min(8, avail), stock='')
    else:
        bad = 'VA outside every PT_LOAD'
    if bad:
        for q in qs:
            rejected.append(('%08X' % va, q['name'], q['source'], bad))
        continue
    merged = []
    seen = {}
    for q in qs:
        k = (q['name'], q['comment'])
        if k in seen:
            seen[k]['sources'].append(q['source'])
            continue
        e = dict(name=q['name'], comment=q['comment'], sources=[q['source']], only='')
        seen[k] = e
        merged.append(e)
    row['requests'] = merged
    rows.append(row)

json.dump(dict(sha256=ELF_SHA, rows=rows, queue_files=QFILES), open(W + 'manifest.json', 'w', encoding='utf-8'), ensure_ascii=False)
with open(W + 'manifest-rejected.tsv', 'w', encoding='utf-8', newline='') as f:
    w = csv.writer(f, delimiter='\t')
    w.writerow(('va', 'name', 'source', 'reason'))
    w.writerows(rejected)
print('requests', len(reqs), 'addresses', len(rows), 'rejected', len(rejected), 'symtab auto-skipped', sym_skipped)
print(collections.Counter(q['source'].split('/')[0] for q in reqs).most_common(40))
