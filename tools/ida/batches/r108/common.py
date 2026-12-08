import csv, re, struct, collections, json
R = 'D:/SkylineVice/'
W = R + 'target/wk-r108-docs/'
ELF = R + '_decomp/ps5-retail/eboot.elf'
AUTO = re.compile(r'(?:sub|loc|locret|unk|byte|word|dword|qword|xmmword|ymmword|zmmword|off|asc|stru|algn|def|jpt|flt|dbl|tbyte|nullsub|j_sub|unknown_libname|a)_[0-9A-Fa-f]+$')


def load_names_file(path=R + 'IDA-Names-PS5-Retail.md'):
    out = {}
    for l in open(path, encoding='utf-8'):
        m = re.match(r'0x([0-9A-Fa-f]{8})\s+(\S+)', l)
        if m:
            out[int(m.group(1), 16)] = m.group(2)
    return out


def load_symtab():
    return list(csv.DictReader(open(R + 'tools/title-startup/installers/retail-1.0-symbols.tsv', encoding='utf-8'), delimiter='\t'))


def load_db(path=W + 'db-names-pre.tsv'):
    db = {}
    for r in csv.DictReader(open(path, encoding='utf-8'), delimiter='\t', quoting=csv.QUOTE_NONE):
        db[int(r['ea'], 16)] = r
    return db


class Elf:
    def __init__(self, path=ELF):
        self.data = open(path, 'rb').read()
        d = self.data
        phoff, = struct.unpack_from('<Q', d, 0x20)
        phentsize, phnum = struct.unpack_from('<HH', d, 0x36)
        self.loads = []
        for i in range(phnum):
            p_type, p_flags, p_offset, p_vaddr, p_paddr, p_filesz, p_memsz, p_align = struct.unpack_from('<IIQQQQQQ', d, phoff + i * phentsize)
            if p_type == 1:
                self.loads.append((p_vaddr, p_offset, p_filesz, p_memsz))

    def locate(self, va):
        for vaddr, off, fsz, msz in self.loads:
            if vaddr <= va < vaddr + msz:
                if va < vaddr + fsz:
                    return ('file', off + (va - vaddr), vaddr + fsz - va)
                return ('bss', None, vaddr + msz - va)
        return (None, None, 0)

    def read(self, va, n):
        kind, off, avail = self.locate(va)
        if kind != 'file':
            return None
        return self.data[off:off + min(n, avail)]
