import json, sys
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
from elfdis import dis
d=json.load(open('guard_sites.json'))
for o in d:
    if not o['inner_targets']: continue
    s=o['site']; start=o['fn'] or s-0x800
    ins=dis(start, s+0x10-start)
    addrs={i.address:i for i in ins}
    real=[]
    for h in o['inner_targets']:
        v=int(h,16)
        i=addrs.get(v)
        if i and (i.mnemonic.startswith('j')):
            real.append(f'{v:08X} {i.mnemonic} {i.op_str}')
    synced = s in addrs
    print(f"{s:08X} synced={synced} real={real}")
