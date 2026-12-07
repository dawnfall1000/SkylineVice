"""SR tracing SRT/user-data recovery from the local shaders.rpf (dev tool, metadata only).

An offline scan of the retail `sr_tracing:*` sgaProg headers and instruction words.
`decl[].off` is a raw FXDB extension field; it is not a flat SRT offset. `fields`
and BVH `dwords` are lexical leads only (not CFG-reaching definitions). The scan
writes derived metadata only; no shader payload is written to disk.
"""
import importlib.util
import json
import mmap
import re
import struct
import sys
from pathlib import Path

import sys as _dump_sys
_dump_sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from dump_path import PackageMember, shaders_rpf
from typing import TypedDict


class Stage(TypedDict):
    flags: int
    key: int
    ext: bytes
    sh: list[tuple[int, int]]
    specials: tuple[int, ...]
    srt_size: int
    direct_slots: list[int | None]
    code: bytes


ROOT = Path(__file__).resolve().parents[2]
_spec = importlib.util.spec_from_file_location('ps5_rt_isa_scan', ROOT / 'tools/census/ps5_rt_isa_scan.py')
isam = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(isam)

LD = {0: 1, 1: 2, 2: 4, 3: 8, 4: 16, 8: 1, 9: 2, 10: 4, 11: 8, 12: 16}
BVH_OPS = (0xE6, 0xE7)


def open_rpf(path=None):
    path = path if path is not None else shaders_rpf()
    if isinstance(path, PackageMember):  # SKYLINEVICE_DUMP is a .pkg: no host file to map
        return path.read_bytes()
    with open(path, 'rb') as f:
        return mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)


def find_stages(data, effect='sr_tracing'):
    """name -> marker offset of every `effect:NAME` sgaProg record."""
    out = {}
    for m in re.finditer(rb'sgaProg', data):
        mk = m.start()
        end = mk - 6
        if end < 0 or data[end] != 0:
            continue
        start = data.rfind(b'\x00', max(0, end - 256), end) + 1
        nm = bytes(data[start + 1:end]).decode('ascii', 'replace')
        if nm.startswith(effect + ':'):
            out.setdefault(nm[len(effect) + 1:], mk)
    return out


def stage(data, mk) -> Stage:
    end = mk - 6
    start = data.rfind(b'\x00', max(0, end - 256), end) + 1
    pos = start + 1 + data[start]
    flags = data[pos]
    pos += 1
    wl = struct.unpack_from('<I', data, pos)[0]
    pos += 4 + wl
    key = struct.unpack_from('<Q', data, pos)[0]
    pos += 8 + 0x90
    el = struct.unpack_from('<I', data, pos)[0]
    ext = bytes(data[pos + 4:pos + 4 + el])
    h = mk + 16
    hs, sz = struct.unpack_from('<II', data, mk + 8)

    def rel(field):
        off = struct.unpack_from('<q', data, h + field)[0]
        if not off:
            raise ValueError(f'missing shader table at {h + field:#x}')
        return h + field + off

    _, _, _, nsh = struct.unpack_from('<HBBB', data, h + 0x58)
    sh = [struct.unpack_from('<II', data, rel(0x20) + 8 * i) for i in range(nsh)]
    sp = struct.unpack_from('<12I', data, rel(0x28))
    user = rel(0x08)
    direct = user + struct.unpack_from('<q', data, user)[0]
    extended, srt_size, direct_count = struct.unpack_from('<HHH', data, user + 0x28)
    if extended != 0 or direct_count != 11 or direct < h or direct + direct_count * 2 > h + hs:
        raise ValueError(f'unsupported user data header at {user:#x}')
    direct_slots = [None if v == 0xFFFF else v for v in struct.unpack_from('<11H', data, direct)]
    return Stage(flags=flags, key=key, ext=ext, sh=sh, specials=sp, srt_size=srt_size,
                 direct_slots=direct_slots, code=bytes(data[h + hs:h + hs + sz]))


def declarations(ext):
    """Extension = semantic binding table: u16 count, 6 pad bytes, then 24-byte rows
    {b0 kind/class, b1 type, b2, b3, u32 w1 (stage/size mask), u32 w2, u32 srt_offset,
    u32 hash, u32 alt_hash}. class = (b0 >> 4) & 3, as `semantic_declarations` in
    startup_effect_db.rs."""
    cnt = struct.unpack_from('<H', ext, 0)[0]
    if 8 + cnt * 24 > len(ext):
        raise ValueError('truncated semantic declaration table')
    rows = []
    for i in range(cnt):
        r = ext[8 + 24 * i:8 + 24 + 24 * i]
        rows.append(dict(b0=r[0], b1=r[1], b2=r[2], b3=r[3],
                         w1=struct.unpack_from('<I', r, 4)[0], w2=struct.unpack_from('<I', r, 8)[0],
                         off=struct.unpack_from('<I', r, 12)[0],
                         hash=struct.unpack_from('<I', r, 16)[0], alt=struct.unpack_from('<I', r, 20)[0]))
    return rows


def user_sgprs(st):
    rsrc2 = dict(st['sh'])[0x213]
    return (rsrc2 >> 1) & 0x1F


def workgroup(st):
    d = dict(st['sh'])
    return [d[0x207] & 0xFFFF, d[0x208] & 0xFFFF, d[0x209] & 0xFFFF]


def smem(w):
    w0, w1 = w[0], w[1]
    return (w0 >> 18) & 0xFF, (w0 >> 6) & 0x7F, (w0 & 0x3F) * 2, w1 & 0x1FFFFF, (w1 >> 25) & 0x7F


def trace(code, used):
    """Lexical SGPR leads, not branch-aware provenance: s_load, s_mov, ordinary writes."""
    ins = isam.walk(code)
    org = {}
    bvh = []
    fields = {}

    def desc(reg):
        o = org.get(reg)
        if o is None:
            if reg < used:
                return 'u%d' % reg
            if reg in (106, 107):
                return 'vcc'
            return 's%d?' % reg
        return o[1] if o[0] in ('ld', 'mov') else 'calc'
    for i, enc, w in ins:
        a = i * 4
        w0 = w[0]
        if enc == 'SMEM':
            op, sd, sb, off, so = smem(w)
            n = LD.get(op, 1)
            base = desc(sb)
            fields.setdefault(base, set()).add((off, n * 4))
            for k in range(n):
                org[sd + k] = ('ld', '[%s%s+%#x]' % (base, '' if so == 125 else '+s%d' % so, off + 4 * k), a)
        elif enc == 'SOP1':
            op = (w0 >> 8) & 0xFF
            sd = (w0 >> 16) & 0x7F
            ss = w0 & 0xFF
            if op in (3, 4) and ss < 106:
                for k in range(1 if op == 3 else 2):
                    org[sd + k] = ('mov', desc(ss + k), a)
            elif sd < 106:
                org[sd] = ('calc', a)
        elif enc in ('SOP2', 'SOPK'):
            sd = (w0 >> 16) & 0x7F
            if sd < 106:
                org[sd] = ('calc', a)
        elif enc == 'VOP1' and ((w0 >> 9) & 0xFF) == 2:
            sd = (w0 >> 17) & 0xFF
            if sd < 106:
                org[sd] = ('calc', a)
        elif enc == 'MIMG' and isam.mimg_op(w0) in BVH_OPS:
            srs = ((w[1] >> 16) & 0x1F) * 4
            bvh.append(dict(at=a, op=isam.mimg_op(w0), srsrc=srs, dwords=[desc(srs + k) for k in range(4)]))
    return bvh, fields


def scan(data=None):
    data = data or open_rpf()
    marks = find_stages(data)
    out = {}
    for ordinal, (name, mk) in enumerate(marks.items()):
        st = stage(data, mk)
        used = user_sgprs(st)
        bvh, fields = trace(st['code'], used)
        user_range = st['specials'][5] & 0xFFFF, st['specials'][5] >> 16
        if user_range != (0, used):
            raise ValueError(f'{name}: COMPUTE_PGM_RSRC2 differs from header user range')
        out[name] = dict(
            ordinal=ordinal, user_sgprs=used, srt_dwords=st['srt_size'],
            direct_slots=st['direct_slots'], workgroup=workgroup(st),
            modifier=st['specials'][4], decl=declarations(st['ext']), bvh=bvh,
            fields={k: sorted(v) for k, v in fields.items()})
    return out


if __name__ == '__main__':
    res = scan()
    json.dump(res, open(sys.argv[1], 'w'), indent=1) if len(sys.argv) > 1 else print(len(res), 'passes')
