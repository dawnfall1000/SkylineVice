"""r55-n5 byte checks: read ELF VA bytes from eboot.elf and the same RVA (+0x10000) from a PE.

Usage: py -3.12 tools/census/r55_n5_bytes.py <eboot.elf> <retail.exe> VA[:LEN] ...
Prints VA, ELF bytes, PE bytes, match. GPU-free, read-only.
"""
import struct
import sys


def elf_reader(path):
    data = open(path, 'rb').read()
    phoff = struct.unpack_from('<Q', data, 0x20)[0]
    phentsize, phnum = struct.unpack_from('<HH', data, 0x36)
    loads = []
    for i in range(phnum):
        p_type, _, p_offset, p_vaddr, _, p_filesz, _, _ = struct.unpack_from('<IIQQQQQQ', data, phoff + i * phentsize)
        if p_type == 1:
            loads.append((p_vaddr, p_offset, p_filesz))

    def read(va, n):
        for v, o, s in loads:
            if v <= va and va + n <= v + s:
                return data[o + va - v:o + va - v + n]
        return None
    return read


def pe_reader(path):
    data = open(path, 'rb').read()
    pe = struct.unpack_from('<I', data, 0x3C)[0]
    nsec = struct.unpack_from('<H', data, pe + 6)[0]
    opt = struct.unpack_from('<H', data, pe + 20)[0]
    sec = pe + 24 + opt
    secs = []
    for i in range(nsec):
        vsize, vaddr, rsize, rptr = struct.unpack_from('<IIII', data, sec + 40 * i + 8)
        secs.append((vaddr, max(vsize, rsize), rptr, rsize))

    def read(rva, n):
        for va, vs, rp, rs in secs:
            if va <= rva and rva + n <= va + min(vs, rs):
                return data[rp + rva - va:rp + rva - va + n]
        return None
    return read


def main():
    er = elf_reader(sys.argv[1])
    pr = pe_reader(sys.argv[2])
    for arg in sys.argv[3:]:
        va, _, ln = arg.partition(':')
        va = int(va, 16)
        n = int(ln or '6')
        e = er(va, n)
        p = pr(va + 0x10000, n)
        print(f'{va:08X}\t{e.hex() if e else "-"}\t{p.hex() if p else "-"}\t{"match" if e and e == p else "DIFF"}')


if __name__ == '__main__':
    main()
