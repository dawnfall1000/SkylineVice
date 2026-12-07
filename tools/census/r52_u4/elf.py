"""Static ELF helpers for r52-u4 (menu UI traversal walk). GPU-free, read-only.

ELF VA throughout; PE RVA = VA + 0x10000. Relocations: R_X86_64_RELATIVE
addends from the dynamic RELA table (the file data holds unrelocated zeros).
"""
import mmap
import struct
from collections import defaultdict

from capstone import CS_ARCH_X86, CS_MODE_64, Cs
from capstone.x86_const import X86_OP_IMM, X86_OP_MEM, X86_REG_RIP

ELF = r'D:/SkylineVice/_decomp/ps5-retail/eboot.elf'
_f = open(ELF, 'rb')
m = mmap.mmap(_f.fileno(), 0, access=mmap.ACCESS_READ)
_hdr = struct.unpack_from('<16sHHIQQQIHHHHHH', m)
PH = [struct.unpack_from('<IIQQQQQQ', m, _hdr[5] + i * _hdr[9]) for i in range(_hdr[10])]
LOADS = [(p[3], p[3] + p[6], p[2], p[5], p[1]) for p in PH if p[0] == 1]  # va, va_end(mem), off, filesz, flags
cs = Cs(CS_ARCH_X86, CS_MODE_64)
cs.detail = True


def va2o(va):
    for s, e, off, fsz, fl in LOADS:
        if s <= va < s + fsz:
            return off + va - s
    return None


def o2va(o):
    for s, e, off, fsz, fl in LOADS:
        if off <= o < off + fsz:
            return s + o - off
    return None


def read(va, n):
    o = va2o(va)
    return bytes(m[o:o + n]) if o is not None else b''


_dyn = next(p for p in PH if p[0] == 2)
_tags = {}
for _i in range(_dyn[5] // 16):
    _t, _v = struct.unpack_from('<qQ', m, _dyn[2] + _i * 16)
    if _t == 0:
        break
    _tags.setdefault(_t, _v)
REL = {}
_base = va2o(_tags[7])
for _i in range(_tags[8] // 24):
    _ro, _ri, _ra = struct.unpack_from('<QQq', m, _base + _i * 24)
    if _ri & 0xffffffff == 8:
        REL[_ro] = _ra & 0xffffffffffffffff
BY_ADDEND = defaultdict(list)
for _k, _v in REL.items():
    BY_ADDEND[_v].append(_k)


def q(va):
    if va in REL:
        return REL[va]
    b = read(va, 8)
    return struct.unpack('<Q', b)[0] if len(b) == 8 else None


def d(va):
    return struct.unpack('<I', read(va, 4))[0]


def cstr(va, n=96):
    b = read(va, n)
    return b.split(b'\0')[0].decode('latin1')


def dis(va, n=0x40):
    return list(cs.disasm(read(va, n), va))


def lin(va, end):
    """Linear disassembly [va, end)."""
    out = []
    while va < end:
        ins = list(cs.disasm(read(va, 16), va, 1))
        if not ins:
            out.append((va, '??', ''))
            va += 1
            continue
        i = ins[0]
        out.append(i)
        va += i.size
    return out


def fmt(i):
    if isinstance(i, tuple):
        return '%08X ??' % i[0]
    extra = ''
    for op in i.operands:
        if op.type == X86_OP_MEM and op.mem.base == X86_REG_RIP:
            extra = '   ; [%08X]' % (i.address + i.size + op.mem.disp)
    return '%08X %-6s %s%s' % (i.address, i.mnemonic, i.op_str, extra)


def show(va, end):
    for i in lin(va, end):
        print(fmt(i))


def code_segments():
    for s, e, off, fsz, fl in LOADS:
        if fl & 1:
            yield s, s + fsz, off


_CALLS = None


def calls_to(target):
    """Direct E8 CALL / E9 JMP sites to target (byte scan, verified by decode)."""
    out = []
    for s, e, off in code_segments():
        buf = m[off:off + (e - s)]
        for op in (b'\xe8', b'\xe9'):
            i = buf.find(op)
            while i != -1:
                if i + 5 <= len(buf):
                    rel = struct.unpack_from('<i', buf, i + 1)[0]
                    if s + i + 5 + rel == target:
                        out.append((s + i, op == b'\xe8'))
                i = buf.find(op, i + 1)
    return out


def rip_refs(lo, hi, segs=None):
    """Instructions with a RIP-relative operand targeting [lo,hi). Byte-scan for disp32."""
    out = []
    for s, e, off in code_segments():
        buf = m[off:off + (e - s)]
        # scan every position as a potential disp32 end; check decode window
        for pos in range(0, len(buf) - 4):
            disp = struct.unpack_from('<i', buf, pos)[0]
            # instruction end is >= pos+4; try common case end == pos+4 (+imm sizes 0/1/4)
            for tail in (0, 1, 4):
                t = s + pos + 4 + tail + disp
                if lo <= t < hi:
                    for back in range(1, 8):
                        st = s + pos - back
                        ins = list(cs.disasm(read(st, 16), st, 1))
                        if ins and ins[0].size == back + 4 + tail:
                            for o in ins[0].operands:
                                if o.type == X86_OP_MEM and o.mem.base == X86_REG_RIP and st + ins[0].size + o.mem.disp == t:
                                    out.append((t, st, fmt(ins[0])))
    return sorted(set(out))
