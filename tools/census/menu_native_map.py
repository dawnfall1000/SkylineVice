"""Reproduce the Americas v0.1.100 handler census; local input files only."""
import argparse
import csv
import hashlib
import struct
import zipfile
from collections import Counter
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    for key in ('archive', 'retail', 'output'):
        p.add_argument(key, type=Path)
    args = p.parse_args()
    with zipfile.ZipFile(args.archive) as z:
        member, = [n for n in z.namelist() if n.replace('\\', '/').endswith('7.xx/data/GTA6Menu/GTA6Menu.prx')]
        menu = z.read(member)
    elf = args.retail.read_bytes()
    if hashlib.sha256(elf).hexdigest() != '8864ed044f9348e2121ad1828fa64f9356daf5884e47dbb7c0024d40e04a679a':
        raise ValueError('unknown retail input')
    # The PRX uses a plain SELF segment for the sorted 16-byte lookup records.
    if hashlib.sha256(args.archive.read_bytes()).hexdigest() != '7508d231443bb1420cba77dd41e695eaa82902f47af1304e7914e3069a60a5da':
        raise ValueError('unknown menu input')
    table = 0x349e0 + (0xe9050 - 0x34000)
    records = list(struct.iter_unpack('<QII', menu[table:table+6472*16]))
    assert len({h for h, _, _ in records}) == 6472 and records == sorted(records)
    ph = [struct.unpack_from('<IIQQQQQQ', elf, 64+i*56) for i in range(struct.unpack_from('<H',elf,56)[0])]

    def offset(va):
        return next(s[2]+va-s[3] for s in ph if s[0]==1 and s[3]<=va<s[3]+s[5])

    hdr = next(s for s in ph if s[0]==0x6474e550)
    off, va = hdr[2:4]
    assert elf[off:off+4] == bytes.fromhex('011b033b')
    count, = struct.unpack_from('<I',elf,off+8)
    fdes = {va+initial:va+fde for initial,fde in struct.iter_unpack('<ii',elf[off+12:off+12+count*8])}
    out = []
    for h, entry, reserved in records:
        assert not reserved
        end = None
        if entry in fdes:
            f = offset(fdes[entry]); relative, size = struct.unpack_from('<iI',elf,f+8)
            assert fdes[entry]+8+relative == entry and size > 0
            end = entry+size
        literal = -1 if end is None else elf.find(struct.pack('<Q',h),offset(entry),offset(end-1)+1)
        status = 'literal_in_FDE' if literal >= 0 else 'no_literal_in_FDE' if end else 'no_entry_FDE'
        out.append((f'{h:016X}',f'{entry:08X}',f'{end:08X}' if end else '',f'{entry+literal-offset(entry):08X}' if literal>=0 else '',status))
    args.output.parent.mkdir(exist_ok=True, parents=True)
    with args.output.open('w',newline='') as f:
        w=csv.writer(f,delimiter='\t');w.writerow(('hash','handler_elf_va','fde_end_exclusive','literal_elf_va','evidence'));w.writerows(out)
    with args.output.open() as f:
        assert list(csv.reader(f,delimiter='\t'))[1:] == [list(row) for row in out]
    print(dict(Counter(row[-1] for row in out)))


if __name__ == '__main__':
    main()
