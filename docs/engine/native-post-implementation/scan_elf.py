"""Read-only focused RIP xrefs and disassembly from the canonical ELF."""
import argparse, json, re, struct
from pathlib import Path
from capstone import Cs, CS_ARCH_X86, CS_MODE_64
p = argparse.ArgumentParser()
p.add_argument('--xref', type=lambda x:int(x,16))
p.add_argument('--start', type=lambda x:int(x,16))
p.add_argument('--end', type=lambda x:int(x,16))
a=p.parse_args()
b=Path('D:/SkylineVice/_decomp/ps5-retail/eboot.elf').read_bytes()
phoff=struct.unpack_from('<Q', b, 32)[0]
phsize,phnum=struct.unpack_from('<HH', b, 54)
segments=[]
for i in range(phnum):
    typ,flags,off,va,pa,fs,ms,align=struct.unpack_from('<IIQQQQQQ',b,phoff+i*phsize)
    if typ==1: segments.append((off,va,fs,flags))
md=Cs(CS_ARCH_X86,CS_MODE_64); md.detail=True
if a.xref:
    # RIP-relative instructions most often consist of rex + opcode + modrm + disp32;
    # verify candidates by decoding, including instructions with trailing immediates.
    found={}
    for off,va,fs,flags in segments:
        if not flags&1: continue
        for m in re.finditer(rb'[\x05\x0d\x15\x1d\x25\x2d\x35\x3d]\x00{0}', b[off:off+fs]):
            pos=off+m.start()
            if pos+5>off+fs: continue
            disp=struct.unpack_from('<i',b,pos+1)[0]
            for tail in (0,1,4):
                if va+pos-off+5+tail+disp!=a.xref: continue
                for back in range(1,5):
                    st=pos-back
                    ins=next(md.disasm(b[st:st+15],va+st-off,count=1),None)
                    if ins and 'rip' in ins.op_str and ins.address+ins.size==va+pos-off+5+tail:
                        if any(op.type==3 and ins.reg_name(op.mem.base)=='rip' and ins.address+ins.size+op.mem.disp==a.xref for op in ins.operands):
                            found[ins.address]=f'{ins.address:08X}: {ins.mnemonic} {ins.op_str}'
    print('\n'.join(found[k] for k in sorted(found)))
else:
    for off,va,fs,flags in segments:
        if va<=a.start<va+fs:
            for ins in md.disasm(b[off+a.start-va:off+a.end-va],a.start):
                print(f'{ins.address:08X}: {ins.bytes.hex()} {ins.mnemonic} {ins.op_str}'.rstrip())
            break