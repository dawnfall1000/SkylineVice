"""Export the verified PS5 retail VM dispatch slots from ELF RELA records."""
import argparse
import csv
import hashlib
import struct
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('elf', type=Path)
    p.add_argument('output', type=Path)
    args = p.parse_args()
    d = args.elf.read_bytes()
    assert hashlib.sha256(d).hexdigest() == '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a'
    ph = [struct.unpack_from('<IIQQQQQQ',d,64+56*i) for i in range(struct.unpack_from('<H',d,56)[0])]
    def off(v):
        return next(x[2]+v-x[3] for x in ph if x[0]==1 and x[3]<=v<x[3]+x[5])
    dyn = next(x for x in ph if x[0]==2)
    tags = dict(struct.iter_unpack('<QQ',d[dyn[2]:dyn[2]+dyn[5]])); assert tags[9]==24
    begin=off(tags[7]); table=0x9ed8230; targets={}
    for slot, typ, target in struct.iter_unpack('<QQq',d[begin:begin+tags[8]]):
        if table<=slot<table+530*8:
            index,rem=divmod(slot-table,8)
            assert typ==8 and not rem and index not in targets and 0xf8eca0<=target<0xf98518
            targets[index]=target
    assert set(targets)==set(range(530)) and targets[(0xcd1f*0x3315)&65535]==0xf953f0
    rows=[(str(i),f'{(i*pow(0x3315,-1,65536))&65535:04X}',f'{targets[i]:08X}') for i in range(530)]
    args.output.parent.mkdir(exist_ok=True,parents=True)
    with args.output.open('w',newline='') as f:
        w=csv.writer(f,delimiter='\t');w.writerow(('slot','encoded_opcode','ps5_handler_elf_va'));w.writerows(rows)
    with args.output.open() as f:
        assert list(csv.reader(f,delimiter='\t'))[1:]==[list(x) for x in rows]
    print(len(rows),'slots;',len(set(targets.values())),'distinct targets')


if __name__=='__main__':
    main()
