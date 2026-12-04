"""r52-u7: build ida-queue-r52-u7.json (names/comments for rows 181..220), bytes checked against the stock ELF."""
import csv, hashlib, json, re, sys
ELF = open('D:/SkylineVice/_decomp/ps5-retail/eboot.elf', 'rb').read()
assert hashlib.sha256(ELF).hexdigest() == '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
names = {}
for l in open('D:/SkylineVice/IDA-Names-PS5-Retail.md', encoding='utf-8'):
    m = re.match(r'0x([0-9A-Fa-f]{8})\s+(\S+)', l)
    if m: names[int(m[1], 16)] = m[2]
wd = 'D:/SkylineVice/target/wk-r52-u7'
rows = list(csv.DictReader(open(f'{wd}/rows.tsv'), delimiter='\t'))
roles = json.load(open(f'{wd}/roles.json'))
ROLE = {187: 'GenericVehicle', 203: 'FullBodyWeaponAnimController', 217: 'Tunables', 216: 'ColorDepthStencilState', 213: None}
q = []; seen = set()
def add(va, name, comment, n=8):
    if va in seen: return
    seen.add(va)
    cur = names.get(va)
    q.append(dict(va=f'{va:08X}', name=cur or name, kind='code', expected_bytes=ELF[va + 0x4000: va + 0x4000 + n].hex(), comment=comment))
add(0x037999C0, 'RegisterRetailRegularStartupSchedulerRows', 'Inference (r52-u7). Ordered registrar calls 223 sites 037999DE..03799E90 (229 row appends; the last call tail-jumps registrar 041E0D60 = row 252, hash A3EB99CC). True scheduler row N = number of appends counting back from row 252; rows 179/180/181 anchor at hashes 038ACC24/3E459916/2F4335A5. Registrars with two appends: 0379B700 (rows 184/185), 03798350 (188/189), 03797DC0 (210/211).')
add(0x03796C10, 'AppendRetailStartupSchedulerRowWithOptionalDependency', 'Inference (r52-u7). (edi=hash, esi=optional dependency, stack = 32-byte {closure, callback, copy, destroy} aggregate); used by 37 of the registrars for rows 181..220.')
add(0x0283DB90, 'AppendRetailStartupSchedulerRowDirect', 'Inference (r52-u7). (rdi=scheduler, esi=hash, stack aggregate); used by registrars 041F5EB0/041CC060/041F2510 (rows 176/183/212).')
add(0x03798070, 'LookupRetailStartupSchedulerRowByHash', 'Inference (r52-u7). Called as (scheduler, hash) before AddRetailStartupSchedulerDependencyEdge 03796A40; dependency hash is in EDX. Row 191 hash 086A33D4 is the hub dependency of rows 192..207, 213; 109 (A599B5CB) is the other common one.')
add(0x08ABEFBD, 'CallRetailSchedulerRowCallbackFromWorker', 'Site: call [r13+0x50] = row callback; AL result r14b gates counted retirement (08ABEFDB). r52-u7 witness tools/boot/r52_u7_witness.py arms this site and 08ABEFC1.', 7)
for r in rows:
    tr = int(r['true_row'])
    if not 181 <= tr <= 220: continue
    cb = int(r['callback'], 16); reg = int(r['registrar'], 16); h = r['hash']
    ro = roles.get(str(tr), {})
    role = ROLE.get(tr)
    base = f'row {tr} hash {h}'
    if cb == 0x01914620:
        add(cb, 'CompleteRetailMetadataStoreStreamingRecord', f'Existing name kept. Body is mov al,1; ret (r52-u7): shared by rows 184 (EB5543D3), 214 (F0FE24E8), 215 (BD1C8AC6), 220 (04A530A9).', 3)
    else:
        nm = f'RunRetail{role}StartupWorker' if role else f'RunRetailStartupJob{h}'
        c = f'{base}. Registered at {int(r["caller"],16):08X} via {reg:08X}. Body {ro.get("body")} {ro.get("body_name","")}. Static census r52-u7 (target/census/r52-gates-u7.tsv). '
        if role: c += f'Candidate role (inference) from strings/callee names {ro.get("strings")}.'
        add(cb, nm, c)
    add(reg, f'RegisterRetailStartupRow{tr}_{h}', f'Registrar for {base}; callback {cb:08X}; append call 0x{int(r["caller"],16):08X} caller. Inference (r52-u7).')
json.dump(q, open('D:/SkylineVice/target/ida-queue-r52-u7.json', 'w'), indent=1)
print(len(q))
