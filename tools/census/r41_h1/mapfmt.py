import sys, struct
sys.path.insert(0, 'D:/SkylineVice/target/wk-r40-g1')
from elfdis import rd, dis
T=0x01342FA5-0+0  # placeholder
table=0x01342FA5 + 0x8a0bd93 - 7 + 0  # lea at 01342F9E len 7 -> rip=01342FA5
table=0x01342FA5+0x8a0bd93
for code in [int(x,16) for x in sys.argv[1:]]:
    off=struct.unpack('<i', rd(table+(code-2)*4,4))[0]
    tgt=table+off
    print(f'code {code:#x} -> {tgt:08X}')
    for i in dis(tgt,0x30)[:6]: print('   ',f'{i.address:08X} {i.mnemonic} {i.op_str}')
