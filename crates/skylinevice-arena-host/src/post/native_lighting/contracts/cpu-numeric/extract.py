"""Read-only ELF extraction; no title execution or database mutation."""
from pathlib import Path
import hashlib, json, struct
from elftools.elf.elffile import ELFFile
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
ROOT=Path(__file__).parent
ELF=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf')
with ELF.open('rb') as f:
    elf=ELFFile(f)
    segments=[(int(s['p_vaddr']),int(s['p_offset']),int(s['p_filesz'])) for s in elf.iter_segments() if s['p_type']=='PT_LOAD']
    def read(va,size):
        for v,o,n in segments:
            if v<=va and va+size<=v+n:
                f.seek(o+va-v);return f.read(size)
        raise ValueError(hex(va))
    cs=Cs(CS_ARCH_X86,CS_MODE_64);cs.detail=True
    start,end=0xC90510,0xC933B6
    data=read(start,end-start)
    rows=[{'va':f'{i.address:08X}','bytes':i.bytes.hex(),'mnemonic':i.mnemonic,'operands':i.op_str} for i in cs.disasm(data,start)]
    (ROOT/'C90510.asm').write_text('\n'.join(f"{r['va']} {r['bytes']:<30} {r['mnemonic']} {r['operands']}".rstrip() for r in rows)+'\n')
    (ROOT/'C90510.instructions.json').write_text(json.dumps(rows,indent=2)+'\n')
    constants={}
    for i in cs.disasm(data,start):
        for op in i.operands:
            if op.type==3 and i.reg_name(op.mem.base)=='rip':
                addr=i.address+i.size+op.mem.disp
                if i.mnemonic.startswith('v'):
                    try: b=read(addr,max(op.size,4))
                    except ValueError:
                        constants[f'{addr:08X}']={'runtime_selected':True,'width':op.size};continue
                    constants[f'{addr:08X}']={'bytes':b.hex(),'f32':list(struct.unpack('<'+'f'*(len(b)//4),b)),'width':op.size}
    (ROOT/'constants.json').write_text(json.dumps(constants,indent=2,allow_nan=True)+'\n')
    (ROOT/'extraction.json').write_text(json.dumps({'source':str(ELF),'range':[hex(start),hex(end)],'range_sha256':hashlib.sha256(data).hexdigest(),'instructions':len(rows),'segments':segments},indent=2)+'\n')
print('extracted',len(rows),'instructions',len(constants),'vector constants')
