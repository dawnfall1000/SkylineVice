"""Exercise the native sampler/draw-state registry (primitive PR2) end to end.

1. Byte preflight of every patch window, anchor, title table and ported stock
   body against the ELF, the baseline PE and the last staged PE (the four TLS
   shim windows per interner already present in a PE are tolerated and masked).
2. The installer on both PEs, and rejection of every damaged window/anchor/table
   byte, damaged TLS window and damaged body byte.
3. The real x64 thunks driven from synthetic callers, running the real retail
   bodies of 0135D4B0, 02F34470, 02F35760 (with their hash/grow helpers and
   the three stock cache initialisers) and 0394D3F0 into the real Rust
   registry. Golden checks compare the registry's native state with the
   console words the stock bodies produced, decoded with the hardware register
   layouts (not the title's tables); real VkSamplers and graphics pipelines are
   created on the RTX device from the registry output.
4. Reader guards, id reuse, dedup, table growth, claim/observe admission and
   the unsupported-input stop.

Usage: py -3.12 test_ps5_state_registry.py [--dll state_registry_fixture.dll]
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
_SV_ROOT = _SV_START.parents[1]
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))


import argparse
import ctypes as C
import hashlib
import random
import struct
import subprocess
import sys
from pathlib import Path

import installers.prim.attach_ps5_state_registry as mod
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.prim.test_ps5_prim_misc import Elf, Image

from tests.prim.prim_fixture_cargo import arena_fixture, build_probe

ROOT = _SV_ROOT
PE = mod._pe

COLOR_BASE, DEPTH_BASE, RASTER_BASE = 0x0E3877F0, 0x0E3851E0, 0x0E384990
TABLE_CELL = 0x0E3BECD0
BORDER_TABLE = 0x0E3BF340


def windows():
    wins = [(elf, bytes.fromhex(raw)) for elf, raw in mod.ENTRY_WINDOWS]
    wins += [(elf, bytes.fromhex(raw)) for elf, raw, *_ in mod._RECORDS + mod._FLUSH]
    wins += [(elf, bytes.fromhex(raw)) for elf, raw in mod._ANCHORS + mod._RECORD_RESUMES]
    wins += [(elf, bytes.fromhex(raw)) for elf, raw in mod.TABLES]
    return wins


def masked_body(read, lo, hi, tls):
    body = bytearray(read(lo, hi - lo))
    for site in tls:
        body[site - lo:site - lo + 9] = mod._TLS_READ
    return bytes(body)


def preflight(elf, images):
    checked = 0
    for va, raw in windows():
        assert elf.read(va, len(raw)) == raw, f'ELF differs at {va:#x}'
        for name, image in images.items():
            assert image.read(PE(va), len(raw)) == raw, f'{name} PE differs at {va:#x}'
        checked += 1
    for lo, hi, digest, tls in mod._BODIES:
        body = elf.read(lo, hi - lo)
        assert hashlib.sha256(body).hexdigest()[:16] == digest, f'ELF body hash {lo:#x}'
        for name, image in images.items():
            got = masked_body(lambda a, n: image.read(PE(a), n), lo, hi, tls)
            assert got == body, f'{name} PE body differs at {lo:#x} beyond the TLS windows'
            for site in tls:
                window = image.read(PE(site), 9)
                assert window == mod._TLS_READ or (window[0] == 0xE9 and window[5:] == b'\x90' * 4), \
                    f'{name} PE TLS window at {site:#x}: {window.hex()}'
        checked += 1
    return checked


def install(read_bytes):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = (target, bytes.fromhex(original))

    mod.install_state_registry(code, 0x10100000,
                               lambda name: imports.setdefault(name, 0x10110000 + 8 * len(imports)), patch, read_bytes)
    return code, imports, patches


def build_dll(out):
    return build_probe(ROOT, out, "state_registry_fixture", arena_fixture(ROOT, "state_registry"))

def color_key(b0, independent, slots, tail=0):
    """slots: 8 tuples (enable, csrc, cdst, cop, asrc, adst, aop, mask)."""
    key = bytearray(68)
    key[0], key[1] = b0, independent
    for i, s in enumerate(slots):
        key[4 + 8 * i:12 + 8 * i] = bytes(s)
    key[2:4] = struct.pack('<H', tail & 0xffff)
    return bytes(key)


def depth_key(**f):
    key = bytearray(24)
    for off, value in f.items():
        key[int(off[1:])] = value
    return bytes(key)


def raster_key(fill, cull, face, bias_byte, clamp, slope, clip, flags):
    key = bytearray(16)
    key[0], key[1], key[2], key[3] = fill, cull, face, bias_byte & 0xff
    key[4:8] = struct.pack('<f', clamp)
    key[8:12] = struct.pack('<f', slope)
    key[12], key[15] = clip, flags
    return bytes(key)


def sampler_key(tag, axes, bias, aniso, compare, flags, border, tail=(0.0, 12.0)):
    key = bytearray(36)
    key[0] = tag
    key[1:4] = bytes(axes)
    key[4:8] = struct.pack('<f', bias)
    key[8], key[9] = aniso, compare
    key[10:12] = struct.pack('<H', flags)
    key[12:28] = struct.pack('<4f', *border)
    key[28:32] = struct.pack('<f', tail[0])
    key[32:36] = struct.pack('<f', tail[1])
    return bytes(key)


def check_sampler_owner(elf, baseline, stage, code, imports, patches, ends):
    """The arena's sole 0394D3F0 owner is byte-identical to the S5-driven thunk."""
    site = PE(0x0394D3F0)
    target, original = patches[site]
    size = ends[ends.index(target) + 1] - target
    pack = mod.SAMPLER_OWNER_EXPORTS[0]
    assert pack == mod._SYMBOLS['pack']

    def owner(read_bytes, at=target):
        out, retargets, names = bytearray(), [], []

        def iat(name):
            names.append(name)
            return imports[name]
        mod.install_sampler_owner(out, at, iat, lambda *a: retargets.append(a), read_bytes)
        return out, retargets, names

    for name, image in (('baseline', baseline), ('stage', stage)):
        out, retargets, names = owner(image.read)
        assert names == [pack] and retargets == [(site, original.hex(), target, b'\xe9')], retargets
        assert bytes(out) == bytes(code[target - 0x10100000:target - 0x10100000 + size]), name
    rejected = 0
    probes = [(0x0394D3F0, 6), (0x0394D3F6, 4), (0x0394D400, 1), (0x0394D6D2, 1), (mod.TABLES[3][0], 4)]
    for va, n in probes:
        for delta in range(n):
            def damaged(rva, size, va=va, delta=delta):
                good = baseline.read(rva, size)
                at = PE(va) + delta - rva
                if 0 <= at < size:
                    good = good[:at] + bytes((good[at] ^ 1,)) + good[at + 1:]
                return good
            try:
                owner(damaged)
            except ValueError:
                rejected += 1
                continue
            raise AssertionError(f'sampler owner accepted a damaged byte at {va:#x}+{delta}')
    print(f'sampler owner 0394D3F0: one cut, one import, thunk identical to the driven claim thunk; '
          f'{rejected} damaged prologue/anchor/body/reduction bytes rejected')


def run(elf, baseline, stage, dll_path):
    print(f'preflight: {preflight(elf, {"baseline": baseline, "stage": stage})} windows/tables/bodies identical '
          'in ELF, baseline PE and staged PE (TLS shim windows masked)')
    for name, image in (('baseline', baseline), ('stage', stage)):
        code, imports, patches = install(image.read)
        assert len(patches) == 10 and set(imports) == set(mod.EXPORTS), imports
        print(f'installer on {name} PE: {len(patches)} cuts, {len(code)} thunk bytes')
    code, imports, patches = install(baseline.read)
    ends = sorted(t for t, _ in patches.values()) + [0x10100000 + len(code)]
    reject = {t: e - 2 for t, e in zip(ends, ends[1:])}
    check_sampler_owner(elf, baseline, stage, code, imports, patches, ends)

    # Every damaged byte of every window, anchor and table head, every TLS window byte
    # and a stride over the stock bodies is rejected before any retarget.
    probes = windows()
    for lo, hi, _d, tls in mod._BODIES:
        # The rel32 of a baseline `jmp shim` (window bytes 1..4) is the one tolerated free field.
        free = {site + k for site in tls for k in range(1, 5)}
        probes += [(lo + k, bytes((elf.read(lo + k, 1)[0],))) for k in range(0, hi - lo, 11) if lo + k not in free]
        for site in tls:
            probes += [(site + k, bytes((elf.read(site + k, 1)[0],))) for k in (0, 5, 6, 7, 8)]
    rejected = 0
    for va, raw in probes:
        for delta in range(len(raw)):
            def damaged(rva, size, va=va, delta=delta):
                good = baseline.read(rva, size)
                at = PE(va) + delta - rva
                if 0 <= at < size:
                    good = good[:at] + bytes((good[at] ^ 1,)) + good[at + 1:]
                return good
            try:
                install(damaged)
            except ValueError:
                rejected += 1
                continue
            raise AssertionError(f'damaged byte accepted at {va:#x}+{delta}')
    print(f'installer rejects {rejected} damaged bytes (windows, anchors, table heads, TLS windows, strided bodies)')

    dll = C.WinDLL(str(dll_path))
    kernel = C.WinDLL('kernel32', use_last_error=True)
    va_alloc = kernel.VirtualAlloc
    va_alloc.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    va_alloc.restype = C.c_void_p
    base = va_alloc(None, 0x10200000, 0x2000, 0x40)
    assert base, C.WinError(C.get_last_error())
    committed = set()

    def commit(rva, size):
        for page in range(rva & -0x1000, (rva + size + 0xfff) & -0x1000, 0x1000):
            if page not in committed:
                assert va_alloc(base + page, 0x1000, 0x1000, 0x40), C.WinError(C.get_last_error())
                committed.add(page)

    def put(rva, body):
        body = bytes.fromhex(body) if isinstance(body, str) else bytes(body)
        commit(rva, len(body))
        C.memmove(base + rva, body, len(body))

    def get(rva, n):
        return C.string_at(base + rva, n)

    def mem(rva, fmt='<Q'):
        return struct.unpack(fmt, get(rva, struct.calcsize(fmt)))

    def setq(rva, value):
        put(rva, struct.pack('<Q', value))

    def copy_elf(lo, hi):
        put(PE(lo), elf.read(lo, hi - lo))

    # --- synthetic image: the real retail bodies, tables and thunks ----------------------------
    BODIES = ((0x0135D4B0, 0x0135DB31), (0x02F34470, 0x02F349E7), (0x02F35760, 0x02F35CB1),
              (0x0394D3F0, 0x0394D73A), (0x0135ACD0, 0x0135B136), (0x03CE4320, 0x03CE4516),
              (0x02F361B0, 0x02F363A6), (0x02F363B0, 0x02F365A4), (0x085057F0, 0x08505899),
              (0x08505370, 0x085057ED), (0x085052D0, 0x0850536E))
    for lo, hi in BODIES:
        copy_elf(lo, hi)
    for lo, hi in ((0x09C7A000, 0x09C97000), (0x09AC2000, 0x09AC3000), (0x09D1B000, 0x09D1C000),
                   (0x09E8C000, 0x09E8E000), (0x09ABD000, 0x09ABF000), (0x0ABD5000, 0x0ABD6000),
                   (0x09D4E000, 0x09D4F000)):
        copy_elf(lo, hi)
    for va, n in ((COLOR_BASE, 0xA100), (DEPTH_BASE, 0x1000), (RASTER_BASE, 0x600), (BORDER_TABLE, 0x4400),
                  (TABLE_CELL & -0x1000, 0x1000), (0x0E7911A8 & -0x1000, 0x1000)):
        commit(PE(va), n)

    scene, tls_cell, tls_block = 0x10100000, 0x10130000, 0x10131000
    alloc_cell, allocator, vtable, heap = 0x10132000, 0x10132100, 0x10132200, 0x10140000
    commit(0x10130000, 0x4000)
    commit(heap, 0xA0000)
    for lo, hi, _d, tls in mod._BODIES:
        for site in tls:
            assert elf.read(site, 9) == mod._TLS_READ
            put(PE(site), b'\x48\x8b\x05' + struct.pack('<i', tls_cell - PE(site) - 7) + b'\x90\x90')
    setq(tls_cell, base + tls_block + 0x1000)
    put(tls_block, b'\0' * 0x1000)
    setq(alloc_cell, base + heap)
    setq(allocator, base + vtable)
    setq(vtable, base + 0x10132400)
    put(0x10132400, '48b8' + struct.pack('<Q', base + alloc_cell).hex() + '488b08'
        '4883c17f4883e180488d1431488910' '4889c8c3')  # bump allocator, size in RSI
    for i in range(4):
        setq(PE(0x0E7911A8) + 8 * i, base + allocator)
    put(PE(0x005D0100), '48b8' + struct.pack('<Q', base + alloc_cell).hex() + '488b08'
        '4883c17f4883e180488d1439488910' '4889c8c3')  # sub_5D0100(size): size in RDI
    put(PE(0x003A4CA0), 'c3')  # free
    put(PE(0x00001000), 'c3')  # lock leaves
    put(PE(0x00001050), 'c3')

    put(scene, code)
    for va, raw, *_ in mod._FLUSH:
        put(PE(va), raw + 'c3')  # exact cut, synthetic return instead of register submission
    flush_by_kind = {kind: PE(va) for va, _, kind, _ in mod._FLUSH}
    raster_reader = 0x10120030
    put(raster_reader, b'\x89\xd0\xe9' + struct.pack('<i', flush_by_kind[2] - (raster_reader + 7)))
    for name, rva in imports.items():
        setq(rva, C.cast(getattr(dll, name.decode()), C.c_void_p).value)
    for addr, (target, raw) in patches.items():
        put(addr, b'\xe9' + struct.pack('<i', target - addr - 5) + b'\x90' * (len(raw) - 5))

    entry, rspcell = 0x10133000, 0x10132500
    setq(rspcell, 0)
    regs = ('48bf', '48be', '48ba', '48b9', '49b8', '49b9')

    def call_sysv(rva, ints=()):
        t = _Thunk(entry)
        t.raw('5657535541544155415641574883ec28')
        t.raw('48b8' + struct.pack('<Q', base + rspcell).hex() + '488920')
        for opcode, word in zip(regs, ints):
            t.raw(opcode + struct.pack('<Q', word & (2**64 - 1)).hex())
        t.rel('e8', rva)
        epilogue = len(t.code)
        t.raw('48b9' + struct.pack('<Q', base + rspcell).hex() + '488b21')
        t.raw('4883c428415f415e415d415c5d5b5f5ec3')
        put(entry, t.code)
        return base + entry + epilogue

    kinds = {'caught': []}
    trap_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    add_handler, remove_handler = kernel.AddVectoredExceptionHandler, kernel.RemoveVectoredExceptionHandler
    add_handler.argtypes, add_handler.restype = (C.c_ulong, trap_ty), C.c_void_p
    remove_handler.argtypes = (C.c_void_p,)
    expect = {'pc': None, 'landing': 0}

    @trap_ty
    def handler(p):
        record, context = p[:2]
        code_ = C.c_uint32.from_address(record).value
        pc = C.c_uint64.from_address(context + 0xf8)
        if expect['pc'] is None or pc.value != expect['pc'] or code_ not in (0xc0000005, 0xc000001d):
            if code_ in (0xc0000005, 0xc000001d, 0xc0000096):
                print(f'unexpected exception {code_:#x} at base+{pc.value - base:#x} (ELF {pc.value - base - 0x10000:#x})',
                      flush=True)
            return 0
        kinds['caught'].append((pc.value, code_))
        C.c_uint64.from_address(context + 0x78).value = 0xdead
        pc.value = expect['landing']
        return -1

    token = add_handler(1, handler)
    assert token

    def invoke(rva, ints=(), trap=None):
        expect['landing'] = call_sysv(rva, ints)
        expect['pc'] = None if trap is None else base + trap
        before = len(kinds['caught'])
        result = C.CFUNCTYPE(C.c_uint64)(base + entry)()
        if trap is None:
            assert len(kinds['caught']) == before, 'unexpected trap'
        else:
            assert result == 0xdead and len(kinds['caught']) == before + 1, (hex(result), kinds)
        expect['pc'] = None
        return result

    image = base
    for name in ('fixture_golden_color', 'fixture_golden_depth', 'fixture_golden_raster'):
        getattr(dll, name).argtypes = (C.c_size_t, C.c_uint32, C.c_char_p, C.c_size_t)
    dll.fixture_golden_sampler.argtypes = (C.c_size_t, C.c_uint32, C.c_void_p, C.c_char_p, C.c_size_t)
    dll.fixture_sampler_error.argtypes = (C.c_size_t, C.c_uint32, C.c_char_p, C.c_size_t)
    dll.fixture_vk_sampler.argtypes = (C.c_size_t, C.c_uint32, C.c_char_p, C.c_size_t)
    dll.fixture_vk_pipeline.argtypes = (C.c_size_t, C.c_uint32, C.c_uint32, C.c_uint32, C.c_char_p, C.c_size_t)
    dll.fixture_stats.argtypes = (C.c_size_t, C.POINTER(C.c_uint64))
    # ctypes uses Win64; dispatch the Rust SysV exports through the same ABI
    # adapter as the synthetic title entry points.
    dll.fixture_claim_sampler.argtypes = (C.c_size_t,)
    dll.fixture_claim_sampler.restype = C.c_uint32
    dll.fixture_claim_draw.argtypes = (C.c_size_t,)
    dll.fixture_claim_draw.restype = C.c_uint32
    for i, symbol in enumerate(('sampler_is_native', 'state_is_native', 'pack')):
        name_symbol = mod._SYMBOLS[symbol]
        at = 0x10120000 + 16 * i
        put(at, b'\xff\x25' + struct.pack('<i', imports[name_symbol] - (at + 6)))

    def guard_sampler(image, slot):
        return invoke(0x10120000, (image, slot)) & 0xffffffff

    def guard_state(image, kind, slot):
        return invoke(0x10120010, (image, kind, slot)) & 0xffffffff

    name = C.create_string_buffer(256)
    n = dll.fixture_device_name(name, 255)
    print('Vulkan device:', name.raw[:n].decode(), 'caps bits', bin(dll.fixture_caps()))
    assert b'RTX' in name.raw[:n]

    def stats():
        out = (C.c_uint64 * 7)()
        dll.fixture_stats(image, out)
        return dict(zip(('colors', 'depths', 'rasters', 'slots', 'specs', 'vk', 'observed'), out))

    err = C.create_string_buffer(512)
    rng = random.Random(0x5EED)
    arena = {'cur': heap + 0x20000}

    def scratch(data):
        arena['cur'] = (arena['cur'] + 0xff) & ~0xff
        rva = arena['cur']
        arena['cur'] += max(len(data), 1)
        put(rva, data)
        return rva

    try:
        # ---- stock cache initialisers (the same code device init runs) ------------------------
        for init in (0x085057F0, 0x08505370, 0x085052D0):
            invoke(PE(init))
        assert mem(PE(COLOR_BASE), '<II') == (0, 0)

        # ---- S1: colour interner ----------------------------------------------------------------
        FACT_OK = list(range(1, 12)) + [14, 15]
        OPS = [1, 2, 3, 4, 5]
        keys, ids, unsupported = [], {}, 0

        def rand_slot():
            enable = rng.choice((0, 1, 1))
            dual = rng.random() < 0.1
            f = lambda: rng.choice(FACT_OK)
            slot = [enable, f(), f(), rng.choice(OPS), f(), f(), rng.choice(OPS), rng.randrange(16)]
            if dual:
                slot[rng.choice((1, 2, 4, 5))] = rng.choice((16, 17, 18, 19))
            return tuple(slot)

        seen = set()
        while len(keys) < 300:
            independent = rng.choice((0, 1))
            slots = [rand_slot() for _ in range(8)] if independent else [rand_slot()] * 8
            if not independent:
                slots = [slots[0]] + [tuple(rng.randrange(256) for _ in range(8)) for _ in range(7)]
            key = color_key(rng.randrange(3), independent, slots, rng.randrange(1 << 32))
            if key not in seen:
                seen.add(key)
                keys.append(key)
        grow_marks = set()
        for key in keys:
            ptr = scratch(key)
            before = stats()['colors']
            ident = invoke(PE(0x0135D4B0), (base + ptr,)) & 0xffff
            assert ident not in ids.values(), 'stock handed out a duplicate id'
            ids[key] = ident
            assert stats()['colors'] == before + 1, 'one native state per distinct key'
            grow_marks.add(mem(PE(COLOR_BASE), '<I')[0])
        assert len(grow_marks) >= 4, grow_marks  # the stock hash table grew repeatedly (32 .. 512)
        # dedup: the same key returns the same id, bumps the stock refcount, adds no native state
        for key in keys[::37]:
            before = stats()
            refs0 = mem(PE(COLOR_BASE + 0x1010 + 2 * ids[key]), '<H')[0]
            assert invoke(PE(0x0135D4B0), (base + scratch(key),)) & 0xffff == ids[key]
            assert mem(PE(COLOR_BASE + 0x1010 + 2 * ids[key]), '<H')[0] == refs0 + 1
            after = stats()
            assert after['colors'] == before['colors'] and after['observed'] == before['observed'] + 1
        # golden: native state vs the stock record's CB words
        golden = 0
        for key in keys:
            rc = dll.fixture_golden_color(image, ids[key], err, 512)
            if rc != 0:
                msg = err.value.decode()
                assert msg.startswith('native decode:'), f'colour id {ids[key]}: {msg}'
                unsupported += 1
            else:
                golden += 1
        print(f'S1 colour 0135D4B0: {len(keys)} distinct keys, stock table grew to capacity {max(grow_marks)}; '
              f'{golden} match the stock CB_BLEND words, {unsupported} declared unsupported (op/factor outside the tables)')
        assert golden > 200

        # ---- S2: depth/stencil interner --------------------------------------------------------
        dkeys, dids, dunsupported = [], {}, 0
        seen = set()
        while len(dkeys) < 200:
            f = dict(_0=rng.randrange(2), _1=rng.randrange(2), _2=rng.randrange(0, 10), _3=rng.randrange(2),
                     _4=rng.randrange(256), _5=rng.randrange(256), _6=rng.randrange(0, 10), _7=rng.randrange(0, 10),
                     _8=rng.randrange(0, 10), _9=rng.randrange(0, 10), _10=rng.randrange(0, 10), _11=rng.randrange(0, 10),
                     _12=rng.randrange(0, 10), _13=rng.randrange(0, 10), _14=rng.randrange(2), _15=rng.randrange(2),
                     _16=rng.randrange(256), _17=rng.randrange(256), _18=rng.randrange(256), _19=rng.randrange(256),
                     _20=rng.randrange(256), _21=rng.randrange(256), _22=rng.choice((1, 1, 1, 0, 2, 255)),
                     _23=rng.choice((1, 1, 1, 0, 2, 255)))
            if rng.random() < 0.04:
                f['_0'] = 2  # non-boolean: native declines, stock still interns
            key = depth_key(**f)
            if key not in seen:
                seen.add(key)
                dkeys.append(key)
        for key in dkeys:
            ident = invoke(PE(0x02F34470), (base + scratch(key),)) & 0xffff
            assert ident not in dids.values()
            dids[key] = ident
        for key in dkeys:
            rc = dll.fixture_golden_depth(image, dids[key], err, 512)
            if rc != 0:
                msg = err.value.decode()
                assert msg.startswith('native decode:') and 'not boolean' in msg, f'depth id {dids[key]}: {msg}'
                dunsupported += 1
        assert stats()['depths'] == len(dkeys)
        print(f'S2 depth/stencil 02F34470: {len(dkeys)} keys, {len(dkeys) - dunsupported} match the stock DB_DEPTH/STENCIL words, '
              f'{dunsupported} non-boolean flag keys declined natively while stock still interned them')
        assert dunsupported >= 1

        # ---- S3: raster interner ---------------------------------------------------------------
        rkeys, rids, seen = [], {}, set()
        while len(rkeys) < 70:
            key = raster_key(rng.choice((0, 1, 2, 3, 4)), rng.choice((0, 1, 2, 3, 4)), rng.choice((0, 1)),
                             rng.choice((0, 0, 1, 5, -3, 127, -128)), rng.choice((0.0, 0.0, 0.01, 1.0)),
                             rng.choice((0.0, 0.0, 0.5, 1.75, -2.0)), rng.choice((0, 1)), rng.randrange(8))
            if key not in seen:
                seen.add(key)
                rkeys.append(key)
        for key in rkeys:
            ident = invoke(PE(0x02F35760), (base + scratch(key),)) & 0xff
            assert ident not in rids.values()
            rids[key] = ident
        for key in rkeys:
            rc = dll.fixture_golden_raster(image, rids[key], err, 512)
            assert rc == 0, f'raster id {rids[key]}: {err.value.decode()}'
        print(f'S3 raster 02F35760: {len(rkeys)} keys match the stock PA_SU_SC_MODE/PA_CL_CLIP/POLY_OFFSET words')

        # ---- S4: id lookup follows the stock key copy (release/reuse) ---------------------------
        victim = next(ids[k] for k in keys if dll.fixture_golden_color(image, ids[k], err, 512) == 0)
        assert guard_state(image, 0, victim) == 0  # a mirrored stock ID is not a claim
        refs_rva = PE(COLOR_BASE + 0x1010 + 2 * victim)
        refs = get(refs_rva, 2)
        put(refs_rva, b'\0\0')
        assert dll.fixture_golden_color(image, victim, err, 512) == -1 and err.value == b'id is not live'
        put(refs_rva, refs)
        assert dll.fixture_golden_color(image, victim, err, 512) == 0
        assert guard_state(image, 0, 600) == 0 and guard_state(image, 3, 0) == 0
        print('S4 live ID lookup follows the stock refcount; mirrored stock IDs do not qualify for the owner guard')

        # ---- S5: sampler packer: claim / observe admission ------------------------------------
        guard = scratch(b'\0' * 0x800)
        table = scratch(b'\x5a' * 0x800)
        base_cell = PE(TABLE_CELL)
        setq(base_cell, 0)  # retired table: the packer is claimed

        def make_key(valid=True):
            axes = [rng.choice((1, 2, 3, 4, 5)) for _ in range(3)] if valid else [rng.choice((0, 6, 9))] + [1, 1]
            flags = rng.choice((0, 1, 4, 5, 0x10, 0x11, 0x14, 0x15, 0x41, 0x40, 0x80, 0x95, 0x100, 0x101, 0x180, 0x1c0, 0x200, 0x280))
            border = rng.choice(((0, 0, 0, 0), (0, 0, 0, 1), (1, 1, 1, 1), (0.25, 0.5, 0.75, 1.0), (0, 0, 0, 0.5)))
            return sampler_key(rng.choice((0, 0, 3)), axes, rng.choice((0.0, 0.0, 0.5, -0.25, 1.75, -5.0, 9.0)),
                               rng.randrange(0, 40), rng.randrange(0, 11), flags, border)

        # one default-startup key (docs/engine/ps5-startup-sampler-default.md): repeat, linear, mip linear
        default = bytes.fromhex('00010101' '00000000' '01011500' '00000000' '00000000' '00000000' '00000000'
                                '00000000' '00004041')
        assert len(default) == 36
        # All defaults share the publication's description decoder; check exact
        # recovered startup inputs, including the logical vs broadcast masks.
        rows = (ROOT / 'target/ps5-state-defaults-keys.tsv').read_text(encoding='utf-8').splitlines()
        blend_keys, mask_keys = [], []
        for row in rows:
            if row.startswith('0x8544') and '\tcolor\t' in row:
                va, _, _, key = row.split('\t')
                if 0x08544104 <= int(va, 16) <= 0x085442CB:
                    blend_keys.append(bytes.fromhex(key))
                if int(va, 16) == 0x08544028:
                    mask_keys.append(bytes.fromhex(key))
        assert len(blend_keys) == 12 and len(mask_keys) == 256
        dll.fixture_defaults.argtypes = (C.c_char_p, C.c_char_p)
        dll.fixture_default_mask.argtypes, dll.fixture_default_mask.restype = (C.c_uint8,), C.c_uint32
        assert dll.fixture_defaults(b''.join(blend_keys), default) == 1
        for mask, key in zip(range(255, -1, -1), mask_keys, strict=True):
            assert dll.fixture_default_mask(mask) == sum(key[11 + 8*i] << (4*i) for i in range(8))
        print('S5 existing publication recipes: 1 exact sampler, 12 blend defaults and 256 logical colour masks')
        # No claim and a null table: stop (2) at the thunk UD2, never the faulting stock body.
        assert invoke(0x10120020, (image, base + scratch(default), 7)) & 0xffffffff == 2
        assert guard_sampler(image, 7) == 0  # null cell alone does not claim stock
        assert dll.fixture_claim_sampler(image + 1) == 0 and dll.fixture_claim_sampler(image) == 1
        invoke(PE(0x0394D3F0), (base + scratch(default), 7))
        assert mem(base_cell) == (0,) and guard_sampler(image, 7) == 1
        setq(base_cell, base + table)
        invoke(PE(0x0394D3F0), (base + scratch(default), 8))  # observed + stock
        assert guard_sampler(image, 8) == 0 and guard_sampler(image + 1, 7) == 0
        words = get(table + 16 * 8, 16)
        assert words == bytes.fromhex('00000000' '00f0ff00' '0000500a' '00000000'), words.hex()  # docs: 00000000 00FFF000 0A500000 0
        for slot in (7, 8):
            assert dll.fixture_golden_sampler(image, slot, C.c_void_p(base + table + 16 * 8), err, 512) == 0, err.value
        print('S5 default startup sampler key decodes to repeat/linear/linear-mip/LOD 0..4095/256 and matches the stock S# words')

        stock_equal = declined = border_custom = 0
        reject_pc = reject[patches[PE(0x0394D3F0)][0]]
        for i in range(300):
            key = make_key(valid=rng.random() > 0.05)
            kp = base + scratch(key)
            a, b = 16 + (i % 100), 16 + ((i + 50) % 100)
            put(table, b'\x5a' * 0x800)
            setq(base_cell, base + table)
            invoke(PE(0x0394D3F0), (kp, b))  # live table: observed, stock packer runs unchanged
            rc_b = dll.fixture_sampler_error(image, b, err, 512)
            msg = err.value.decode()
            assert get(table + 16 * b, 16) != b'\x5a' * 16, 'stock packer did not write the live table'
            setq(base_cell, 0)  # retired table
            if rc_b == 0:
                invoke(PE(0x0394D3F0), (kp, a))  # claimed: returns through the native ret
                assert dll.fixture_sampler_error(image, a, err, 512) == 0
                assert dll.fixture_golden_sampler(image, b, C.c_void_p(base + table + 16 * b), err, 512) == 0, \
                    f'key {key.hex()}: {err.value.decode()}'
                assert dll.fixture_golden_sampler(image, a, C.c_void_p(base + table + 16 * b), err, 512) == 0
                stock_equal += 1
                border_custom += mem(table + 16 * b + 12, '<I')[0] >> 30 == 3
            else:
                invoke(PE(0x0394D3F0), (kp, a), trap=reject_pc)  # unrepresentable: focused UD2
                assert any(m in msg for m in ('address code', 'reserved', 'min/max reduction', 'outside the verified pool')), msg
                declined += 1
        print(f'S5 sampler 0394D3F0: {stock_equal} random keys decode identically to the stock S# '
              f'(address/filter/aniso/compare/LOD range/bias-sec/reduction/border), {border_custom} with custom border; '
              f'{declined} undecodable keys trap natively while the table is retired and run stock on a live table')
        assert stock_equal > 150 and declined > 0 and border_custom > 0

        # claimed path leaves the table untouched
        setq(base_cell, 0)
        put(guard, b'\xa5' * 0x800)
        invoke(PE(0x0394D3F0), (base + scratch(default), 120))
        assert get(guard, 0x800) == b'\xa5' * 0x800
        # unsupported key with the retired table: focused UD2 (the stock packer would fault), nothing recorded as native
        bad = sampler_key(0, (9, 1, 1), 0.0, 0, 0, 0, (0, 0, 0, 0))
        before = stats()['slots']
        invoke(PE(0x0394D3F0), (base + scratch(bad), 121), trap=reject_pc)
        assert guard_sampler(image, 121) == 0 and stats()['slots'] == before + 1
        out_of_pool = sampler_key(0, (1, 1, 1), 0.0, 0, 0, 0xff80, (0, 0, 0, 0))
        invoke(PE(0x0394D3F0), (base + scratch(out_of_pool), 121), trap=reject_pc)
        assert guard_sampler(image, 121) == 0
        # a slot beyond the 0x800-byte table also stops (stock would overflow)
        invoke(PE(0x0394D3F0), (base + scratch(default), 0x80), trap=reject_pc)
        print('S5 claim contract: native packer leaves the retired table untouched; unrepresentable key or slot >= 0x80 traps at the thunk UD2')

        # ---- S6: real Vulkan objects from the registry -----------------------------------------
        created = skipped = 0
        reasons = set()
        for slot in sorted({16 + (i % 100) for i in range(300)}):
            rc = dll.fixture_vk_sampler(image, slot, err, 512)
            if rc == 1:
                created += 1
            elif rc == 0:
                skipped += 1
                reasons.add(err.value.decode())
            else:
                msg = err.value.decode()
                assert dll.fixture_sampler_error(image, slot, err, 512) == 1, msg  # undecodable slot
        s = stats()
        assert created > 50 and s['vk'] <= s['specs'] and s['vk'] > 0
        print(f'S6 VkSamplers created on {name.raw[:n].decode()}: {created} slots -> {s["vk"]} distinct VkSampler '
              f'(dedup of {s["specs"]} distinct specs), {skipped} declined at materialization {sorted(reasons)}')

        built = pskipped = 0
        reasons = set()
        pool_c = [ids[k] for k in keys]
        pool_d = [dids[k] for k in dkeys]
        pool_r = [rids[k] for k in rkeys]
        for _ in range(60):
            c, d, r = rng.choice(pool_c), rng.choice(pool_d), rng.choice(pool_r)
            rc = dll.fixture_vk_pipeline(image, c, d, r, err, 512)
            if rc == 1:
                built += 1
            else:
                msg = err.value.decode()
                assert rc == 0 or 'native' in msg or 'no Vulkan equivalent' in msg or 'not boolean' in msg \
                    or 'blend' in msg or 'indexes past' in msg, msg
                pskipped += 1
                reasons.add(msg[:60])
        assert built >= 15, (built, reasons)
        print(f'S6 graphics pipelines created on the RTX from registry colour/depth/raster states: {built} built, '
              f'{pskipped} skipped (declined/unsupported state: {sorted(reasons)[:3]})')

        dll.fixture_compare_variant.argtypes = (C.c_size_t, C.c_uint32)
        assert dll.fixture_compare_variant(image, 7) == 1

        # ---- S7: claimed draw misses keep stock identity but no register packets ----------------
        assert dll.fixture_claim_draw(image + 1) == 0 and dll.fixture_claim_draw(image) == 1
        claimed = []
        for kind, (va, table, ref_off, key_off, record_len, key) in enumerate((
                (0x0135D4B0, COLOR_BASE, 0x1010, 0x1812, 96, color_key(0, 0, [(0, 2, 1, 1, 2, 1, 1, 0xf)] * 8)),
                (0x02F34470, DEPTH_BASE, 0x880, 0xcba, 48, depth_key(_0=1, _1=1, _2=8)),
                (0x02F35760, RASTER_BASE, 0x280, 0x36c, 96, raster_key(3, 1, 1, 0, 0.0, 0.0, 1, 0)),
        )):
            ptr = base + scratch(key)
            ident = invoke(PE(va), (ptr,)) & (0xff if kind == 2 else 0xffff)
            assert guard_state(image, kind, ident) == 1, (kind, ident)
            assert guard_state(image + 1, kind, ident) == 0
            assert get(PE(table + key_off + ident * len(key)), len(key)) == key
            record, = mem(PE(table + 16 + 8 * ident))
            cpu = C.string_at(record, record_len)
            assert cpu[:8] != bytes(8) and cpu[8:16] != bytes(8)
            assert cpu[16:] == (bytes(76) + bytes.fromhex('ffffffff') if kind == 0 else bytes(record_len - 16))
            assert invoke(PE(va), (ptr,)) & (0xff if kind == 2 else 0xffff) == ident
            refs_at = PE(table + ref_off + ident * 2)
            assert mem(refs_at, '<H') == (2,)
            put(refs_at, b'\0\0')
            assert guard_state(image, kind, ident) == 0
            put(refs_at, b'\2\0')
            claimed.append(ident)
        assert dll.fixture_vk_pipeline(image, *claimed, err, 512) == 1, err.value
        assert guard_state(image, 0, victim) == 0
        invoke(flush_by_kind[0], (0, 0, 0, victim))  # stock replay, no guard stop
        for kind, ident in enumerate(claimed):
            site = flush_by_kind[kind]
            reader_entry = raster_reader if kind == 2 else site
            invoke(reader_entry, (0, 0, ident, ident), trap=reject[patches[site][0]])
        print('S7 claimed draw misses preserve stock records and IDs, build a real pipeline; flush guards stop only claimed records')

        # ---- S8: retire ------------------------------------------------------------------------
        assert dll.fixture_retire() == 1 and dll.fixture_retire() == 0
        print('S8 retire: samplers destroyed, registry dropped, second retire is a no-op')
        print('all state-registry thunk fixtures passed on:', name.raw[:n].decode())
    finally:
        remove_handler(token)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dll', type=Path, default=None)
    parser.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--baseline', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    parser.add_argument('--stage', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    parser.add_argument('--out', type=Path, default=ROOT / 'target/wk-pr2')
    args = parser.parse_args()
    dll = args.dll or build_dll(args.out)
    run(Elf(args.elf), Image(args.baseline), Image(args.stage), dll.resolve())
