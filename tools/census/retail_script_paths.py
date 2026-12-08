"""Export intra-interpreter static paths for the dispatch TSV. Requires Capstone 5."""
import argparse
import csv
import hashlib
import json
from pathlib import Path

import capstone as cs
from capstone.x86_const import X86_OP_IMM


def main():
    p=argparse.ArgumentParser(description=__doc__)
    for key in ('retail','dispatch','output'):
        p.add_argument(key,type=Path)
    args=p.parse_args();d=args.retail.read_bytes()
    assert hashlib.sha256(d).hexdigest()=='8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
    with args.dispatch.open() as f:
        slots=list(csv.DictReader(f,delimiter='\t'))
    start,end=0xf8eca0,0xf98518
    md=cs.Cs(cs.CS_ARCH_X86,cs.CS_MODE_64);md.detail=True
    body={i.address:i for i in md.disasm(d[start+0x4000:end+0x4000],start)}
    roots={int(s['ps5_handler_elf_va'],16) for s in slots}
    assert len(slots)==530 and len(roots)==484 and roots<=body.keys()
    paths={}
    for root in sorted(roots):
        work=[root];seen=set();calls={};stops={}
        while work:
            a=work.pop()
            if a in seen:continue
            seen.add(a)
            if a not in body:
                stops[a]='outside decoded routine';continue
            i=body[a];n=a+i.size
            if i.group(cs.CS_GRP_CALL):
                calls[a]=i.op_str;work.append(n)
            elif i.group(cs.CS_GRP_JUMP):
                if i.operands[0].type==X86_OP_IMM:work.append(i.operands[0].imm)
                else:stops[a]='indirect jump: '+i.op_str
                if i.mnemonic!='jmp':work.append(n)
            elif i.group(cs.CS_GRP_RET) or i.mnemonic in ('ud2','int3'):
                stops[a]=i.mnemonic
            else:work.append(n)
        paths[f'{root:08X}']={'instructions':[f'{a:08X}' for a in sorted(seen) if a in body], 'calls':{f'{k:08X}':v for k,v in sorted(calls.items())},'frontiers':{f'{k:08X}':v for k,v in sorted(stops.items())}}
    out={'scope':'Static conditional branches, both arms; assumes calls return; no interprocedural expansion, jump-table guessing or runtime coverage. Shared tails are retained.','slots':slots,'paths':paths,'instructions':{f'{a:08X}':f'{i.mnemonic} {i.op_str}'.rstrip() for a,i in body.items()}}
    args.output.write_text(json.dumps(out,separators=(',',':')))
    check=json.loads(args.output.read_text());assert len(check['slots'])==530 and len(check['paths'])==484
    native=check['paths']['00F953F0'];assert native['calls']['00F954D4']=='r12'
    print(len(paths),'paths;',len(body),'decoded instructions;',args.output.stat().st_size,'bytes')


if __name__=='__main__':
    main()
