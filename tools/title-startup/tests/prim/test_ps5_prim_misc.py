"""Exercise the misc buffer-view owner end to end.

1. Byte preflight of every patch window, anchor, ported body and title table
   against the ELF, the baseline PE and the last staged PE.
2. The installer on both PEs (and rejection of any damaged window).
3. The real x64 thunks driven from synthetic callers, running the real retail
   bodies of 014C9990, 02C1F370, 02C16D50 and 01375740 (only the guest
   allocators and TLS reads are stubbed) into the real Rust owner, which
   creates real Vulkan buffers on the RTX device and is read back on the GPU.

Usage: py -3.12 test_ps5_prim_misc.py [--dll prim_misc_fixture.dll] [--stage retail.exe]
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
import struct
import subprocess
import sys
from pathlib import Path

import installers.prim.attach_ps5_prim_misc as mod
from installers.vkcore.attach_ps5_row181_mirror import _Thunk

ROOT = _SV_ROOT
PE = mod._pe
DEPS = ROOT / 'target/arena-host/release/deps'


class Image:
    def __init__(self, path):
        data = Path(path).read_bytes()
        self.data = data
        peoff, = struct.unpack_from('<I', data, 0x3c)
        ns, = struct.unpack_from('<H', data, peoff + 6)
        opt, = struct.unpack_from('<H', data, peoff + 20)
        self.sections = [struct.unpack_from('<8sIIII', data, peoff + 24 + opt + 40 * i) for i in range(ns)]

    def read(self, rva, size):
        for _, _vs, start, filesz, offset in self.sections:
            if start <= rva and rva + size <= start + filesz:
                return self.data[offset + rva - start:offset + rva - start + size]
        raise ValueError(f'not file-backed: {rva:#x}')


class Elf:
    def __init__(self, path):
        self.data = Path(path).read_bytes()
        phoff, = struct.unpack_from('<Q', self.data, 32)
        entsize, count = struct.unpack_from('<HH', self.data, 54)
        self.loads = [struct.unpack_from('<IIQQQQ', self.data, phoff + entsize * i) for i in range(count)]

    def read(self, va, size):
        for kind, _, offset, start, _, filesz in self.loads:
            if kind == 1 and start <= va and va + size <= start + filesz:
                return self.data[offset + va - start:offset + va - start + size]
        raise ValueError(f'not file-backed: {va:#x}')


def windows():
    wins = [(elf, bytes.fromhex(raw)) for elf, raw in (
        mod._STRUCTURED_CALL, mod._STRUCTURED_SIBLING_CALL, mod._READ_VIEW, mod._RANGE_CALL, mod._RETIRE)]
    wins += [(elf, bytes.fromhex(raw)) for elf, raw in mod._ANCHORS]
    wins += [(elf, bytes.fromhex(raw)) for elf, raw in mod._TABLES]
    return wins


def preflight(elf, images):
    checked = 0
    for va, raw in windows():
        assert elf.read(va, len(raw)) == raw, f'ELF differs at {va:#x}'
        for name, image in images.items():
            got = image.read(PE(va), len(raw))
            if got != raw:
                # The TXD destructor cut may replace 002F267E with a jump in a staged PE.
                assert va == 0x002F267E and got[:1] == b'\xe9' and name != 'baseline', \
                    f'{name} PE differs at {va:#x}'
        checked += 1
    for lo, hi, digest in mod._BODIES:
        body = elf.read(lo, hi - lo)
        assert hashlib.sha256(body).hexdigest()[:16] == digest, f'body hash {lo:#x}'
        for name, image in images.items():
            assert image.read(PE(lo), hi - lo) == body, f'{name} PE body differs at {lo:#x}'
        checked += 1
    return checked


def install(read_bytes):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = (target, bytes.fromhex(original))

    mod.install_prim_misc(code, 0x10100000,
                          lambda name: imports.setdefault(name, 0x10110000 + 8 * len(imports)), patch, read_bytes)
    return code, imports, patches


def build_dll(out):
    deps = {p: next(DEPS.glob(p)) for p in ('libash-1a73d902eb6b27d5.rlib', 'libanyhow-f75d33db06c286de.rlib')}
    cmd = ['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
           '--crate-name', 'prim_misc_fixture',
           str(ROOT / 'crates/skylinevice-arena-host/tests/startup_prim_misc_fixture.rs'),
           '--extern', f'ash={deps["libash-1a73d902eb6b27d5.rlib"]}',
           '--extern', f'anyhow={deps["libanyhow-f75d33db06c286de.rlib"]}',
           '-L', f'dependency={DEPS}', '--out-dir', str(out)]
    subprocess.run(cmd, check=True)
    return Path(out) / 'prim_misc_fixture.dll'


def run(elf, baseline, stage, dll_path):
    print(f'preflight: {preflight(elf, {"baseline": baseline, "stage": stage})} windows/bodies identical '
          'in ELF, baseline PE and staged PE (TXD jump at 002F267E tolerated in the stage)')
    for name, image in (('baseline', baseline), ('stage', stage)):
        code, imports, patches = install(image.read)
        assert len(patches) == 5 and PE(mod._STRUCTURED_SIBLING_CALL[0]) in patches
        assert set(imports) == set(mod.EXPORTS), imports
        print(f'installer on {name} PE: {len(patches)} cuts, {len(code)} thunk bytes')
    code, imports, patches = install(baseline.read)
    # Every damaged byte of every window and anchor is rejected before any retarget.
    for va, raw in windows() + [(lo, b'') for lo, _hi, _d in mod._BODIES]:
        for delta in range(max(len(raw), 1)):
            def damaged(rva, size, va=va, delta=delta):
                good = baseline.read(rva, size)
                at = PE(va) + delta - rva
                if 0 <= at < size:
                    good = good[:at] + bytes((good[at] ^ 1,)) + good[at + 1:]
                return good
            try:
                install(damaged)
            except ValueError:
                continue
            raise AssertionError(f'damaged byte accepted at {va:#x}+{delta}')
    print('installer rejects every damaged window byte, anchor, table head and ported body')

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

    def mem(rva, fmt='<Q'):
        return struct.unpack(fmt, C.string_at(base + rva, struct.calcsize(fmt)))

    def setq(rva, value):
        put(rva, struct.pack('<Q', value))

    # --- the synthetic image: real retail bodies, tables and thunks -----------------
    def copy_elf(lo, hi):
        put(PE(lo), elf.read(lo, hi - lo))

    BODIES = ((0x014C9990, 0x014C9D34), (0x014CA270, 0x014CA635), (0x02C1F370, 0x02C1F835),
              (0x02C16D50, 0x02C17051), (0x01375740, 0x01375ADD), (0x01342F90, 0x01343389),
              (0x01364420, 0x01364568))
    for lo, hi in BODIES:
        copy_elf(lo, hi)
    # Jump tables of the MapRetailBufferViewFormat switch (rodata) and the title tables.
    for va, n in ((0x09D4EA00, 0x800), (0x09EC51A0, 0xB7 * 8), (0x09EC5760, 0x3D * 10), (0x09E8DC40, 0x7F * 4)):
        copy_elf(va, va + n)

    scene, iat_base = 0x10100000, 0x10110000
    tls_cell, tls_block = 0x10130000, 0x10131000
    alloc_cell, allocator, vtable, canary = 0x10132000, 0x10132100, 0x10132200, 0x10132300
    heap = 0x10140000
    commit(0x10130000, 0x4000)
    commit(heap, 0x40000)
    commit(PE(0x0E3BEC00), 0x1000)  # legacy pool cells, zero == uninitialised
    commit(PE(0x0E7BB000), 0x2000)

    # Guest TLS: `mov rax, fs:0` -> `mov rax,[rip+tls_cell]` (9 bytes, as the stage's TLS shims do).
    for site in (0x02C1F4E2, 0x02C1F4FD, 0x02C1F772, 0x02C1F798,
                 0x01375766, 0x0137577C, 0x0137587A, 0x013758A0):
        assert elf.read(site, 9) == bytes.fromhex('64488b042500000000')
        put(PE(site), b'\x48\x8b\x05' + struct.pack('<i', tls_cell - PE(site) - 7) + b'\x90\x90')
    setq(tls_cell, base + tls_block + 0x1000)  # TLS base; fields live below it
    put(tls_block, b'\0' * 0x1000)
    # Guest allocator object: vtable[0](obj, size, align) bumps a 128-aligned arena.
    bump = base + heap
    setq(alloc_cell, bump)
    setq(allocator, base + vtable)
    setq(vtable, base + 0x10132400)
    put(0x10132400, '48b8' + struct.pack('<Q', base + alloc_cell).hex() + '488b08'
        '4883c17f4883e180488d1431488910' '4889c8c3')  # size in RSI
    # RendererTailFallbackAllocator[0..3] and the stack-guard slot/canary.
    for i in range(4):
        setq(PE(0x0E7911A8) + 8 * i, base + allocator)
    setq(PE(0x0A3E9FA8), base + canary)
    setq(canary, 0x1122334455667788)
    # sub_5D0100(size, align): the shell allocator (size in RDI); sub_3A4CA0: free.
    put(PE(0x005D0100), '48b8' + struct.pack('<Q', base + alloc_cell).hex() + '488b08'
        '4883c17f4883e180488d1439488910' '4889c8c3')
    put(PE(0x003A4CA0), 'c3')
    put(PE(0x08F67840), '4889f84889d1f3a4c3')  # memcpy(rdi, rsi, rdx)

    # Native bridges: IAT cells hold the real Rust owner's exports.
    put(scene, code)
    for name, rva in imports.items():
        setq(rva, C.cast(getattr(dll, name.decode()), C.c_void_p).value)
    for addr, (target, raw) in patches.items():
        put(addr, b'\xe9' + struct.pack('<i', target - addr - 5) + b'\x90' * (len(raw) - 5))

    # Resume stubs: the retire cut continues into the guest destructor tail.
    put(PE(0x002F2734), 'b8efbe0000c3')

    # --- guest-callable runner ----------------------------------------------------
    entry, rspcell, landing = 0x10133000, 0x10132500, None
    setq(rspcell, 0)
    regs = ('48bf', '48be', '48ba', '48b9', '49b8', '49b9')

    def call_sysv(rva, ints=(), stack=(), preload=''):
        t = _Thunk(entry)
        t.raw('5657535541544155415641574883ec28')  # push rsi,rdi,rbx,rbp,r12-r15; sub rsp,0x28
        t.raw('48b8' + struct.pack('<Q', base + rspcell).hex() + '488920')  # [rspcell] = rsp
        t.raw(preload)
        if len(stack) % 2:
            t.raw('4883ec08')
        for word in reversed(stack):
            t.raw('48b8' + struct.pack('<Q', word & (2**64 - 1)).hex() + '50')
        for opcode, word in zip(regs, ints):
            t.raw(opcode + struct.pack('<Q', word & (2**64 - 1)).hex())
        t.rel('e8', rva)
        epilogue = len(t.code)
        t.raw('48b9' + struct.pack('<Q', base + rspcell).hex() + '488b21')  # rsp = [rspcell]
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
                info = C.c_uint64.from_address(record + 0x20 + 8).value if code_ == 0xc0000005 else 0
                print(f'unexpected exception {code_:#x} at base+{pc.value - base:#x} '
                      f'(ELF {pc.value - base - 0x10000:#x}) access {info - base if info else 0:#x}', flush=True)
            return 0
        kinds['caught'].append((pc.value, code_))
        C.c_uint64.from_address(context + 0x78).value = 0xdead  # RAX
        pc.value = expect['landing']
        return -1

    token = add_handler(1, handler)
    assert token

    def invoke(rva, ints=(), stack=(), preload='', trap=None):
        """Run a guest function; with `trap` the exact faulting PC must be hit."""
        expect['landing'] = call_sysv(rva, ints, stack, preload)
        expect['pc'] = None if trap is None else base + trap
        before = len(kinds['caught'])
        result = C.CFUNCTYPE(C.c_uint64)(base + entry)()
        if trap is None:
            assert len(kinds['caught']) == before
        else:
            assert result == 0xdead and len(kinds['caught']) == before + 1, (hex(result), kinds)
        expect['pc'] = None
        return result

    image = base
    descriptor = dll.fixture_descriptor
    descriptor.argtypes = (C.c_size_t, C.c_size_t, C.POINTER(C.c_uint64))
    read_back = dll.fixture_read_back
    read_back.argtypes = (C.c_uint64, C.c_uint64, C.c_uint64, C.c_void_p)
    for f in (dll.fixture_retain, dll.fixture_release):
        f.argtypes = (C.c_size_t, C.c_size_t)
    dll.fixture_live_views.argtypes = (C.c_size_t,)

    def describe(aux):
        out = (C.c_uint64 * 6)()
        if not descriptor(image, aux, out):
            return None
        return dict(buffer=out[0], offset=out[1], range=out[2], format=out[3], layout=out[4], generation=out[5])

    def gpu_bytes(d, n=None):
        n = d['range'] if n is None else n
        buf = C.create_string_buffer(n)
        assert read_back(d['buffer'], d['offset'], n, buf) == 1
        return buf.raw

    name = C.create_string_buffer(256)
    n = dll.fixture_device_name(name, 255)
    print('Vulkan device:', name.raw[:n].decode())
    assert b'RTX' in name.raw[:n]

    arena = {'cur': heap + 0x20000}

    def scratch(size, fill=None):
        arena['cur'] = (arena['cur'] + 0xff) & ~0xff
        rva = arena['cur']
        arena['cur'] += size
        put(rva, bytes(fill) if fill is not None else b'\0' * size)
        return rva

    def payload(data):
        src = scratch(len(data), data)
        rec = scratch(0x20)
        put(rec, struct.pack('<QQQ', base + src, len(data), 0))
        return base + rec, base + src

    try:
        # ---- S1: 014C9990 from a synthetic caller (kind in a9 because a8 == -1) ----------
        data = bytes((i * 7 + 3) & 0xff for i in range(0x100))
        rec, _ = payload(data)
        obj = invoke(PE(0x014C9990), (16, 0x10, 0, rec, 8, 0), (0xff, 0x2c, 0))
        assert obj, 'structured child'
        o = obj - base
        aux = obj + 0x40
        assert mem(o + 0x28) == (aux,) and mem(o + 8, '<I') == (16,)
        assert mem(o + 0x18)[0] and mem(o + 0x40 + 0x18) == (0,), 'descriptor slot stays null'
        d = describe(aux)
        assert d and d['layout'] == 1 and d['range'] == 0x100 and d['offset'] == 0 and d['buffer'] and d['format'] == 0
        assert gpu_bytes(d) == data, 'GPU readback differs from the engine payload'
        print('S1 structured 014C9990: native alias, 0x100 bytes read back on the GPU')

        # raw (kind 0x27 -> 0x1380) over a retained CPU payload (a4[2] set): no copy, aliased bytes
        raw_data = bytes((i * 13) & 0xff for i in range(256))
        raw_rec, src = payload(raw_data)
        put(raw_rec - base + 16, struct.pack('<Q', src))
        obj2 = invoke(PE(0x014C9990), (64, 4, 0, raw_rec, 8, 0), (0xff, 0x27, 0))
        d2 = describe(obj2 + 0x40)
        assert d2 and d2['layout'] == 2 and d2['range'] == 256 and gpu_bytes(d2) == raw_data
        assert mem(obj2 - base + 0x18) == (src,), 'retained payload pointer, not copied'
        assert d2['buffer'] != d['buffer']

        # typed R32_UINT (kind 0x2A): format preserved through the title table
        typed_data = bytes(range(32))
        trec, _ = payload(typed_data)
        obj3 = invoke(PE(0x014C9990), (8, 4, 0, trec, 8, 0), (0xff, 0x2a, 0))
        d3 = describe(obj3 + 0x40)
        assert d3 and d3['layout'] == 3 and d3['format'] == 98 and d3['range'] == 32  # VK_FORMAT_R32_UINT
        assert gpu_bytes(d3) == typed_data
        print('S1 raw (retained payload) and typed R32_UINT children: roots/aliases verified on the GPU')

        # invalid input: a format the title does not map takes the stock failure path
        trec2, _ = payload(typed_data)
        int41_view = 0x014CA5DB  # INT 41 of the stock view constructor with its pool empty
        before = dll.fixture_live_views(image)
        invoke(PE(0x014C9990), (8, 4, 0, trec2, 8, 0), (0xff, 0x30, 0), trap=PE(int41_view))
        assert dll.fixture_live_views(image) == before
        print('S1 unmapped format: native refuses (0), stock 014CA270 replays and takes its INT 41')

        # ---- S2: 02C1F370 flag-0 read view -------------------------------------------------
        rdata = bytes((i * 5 + 1) & 0xff for i in range(64))
        rrec, _ = payload(rdata)
        shell = scratch(0x80)
        assert invoke(PE(0x02C1F370), (base + shell, 16, 4, 0, rrec, 8), (0,)) & 0xff == 1
        aux2 = mem(shell + 0x28)[0]
        assert aux2 and mem(aux2 - base + 0x18) == (0,)
        d4 = describe(aux2)
        assert d4 and d4['layout'] == 1 and d4['range'] == 64 and gpu_bytes(d4) == rdata
        print('S2 02C1F370 read view: native alias published through the stock [obj+28] store')

        # ---- S3: 02C1F370 flag-2 range view (01375740 -> 01375960) ----------------------------
        sdata = bytes((i * 11 + 9) & 0xff for i in range(48))
        srec, _ = payload(sdata)
        shell2 = scratch(0x80)
        assert invoke(PE(0x02C1F370), (base + shell2, 12, 4, 0, srec, 0xa), (0,)) & 0xff == 1
        aux3 = mem(shell2 + 0x28)[0]
        assert aux3 and mem(aux3 - base + 0x18) == (0,)
        d5 = describe(aux3)
        assert d5 and d5['range'] == 48 and gpu_bytes(d5) == sdata
        print('S3 flag-2 range view: native alias through the clipped 01375740 range')

        # ---- S4: 02C16D50 wrapper (allocates the shell, then 02C1F370) ------------------------
        wdata = bytes((i * 3 + 7) & 0xff for i in range(64))
        wrec, _ = payload(wdata)
        wobj = invoke(PE(0x02C16D50), (16, 4, 0, wrec, 8, 0))
        assert wobj
        waux = mem(wobj - base + 0x28)[0]
        d6 = describe(waux)
        assert d6 and d6['range'] == 64 and gpu_bytes(d6) == wdata
        print('S4 02C16D50: shell allocated by the stock wrapper, view bound natively')

        # The 03305xxx raw outputs have no initializer. A readable CPU backing
        # is deliberately NOT provided to the bridge; the Vulkan range must
        # still publish without touching those bytes.
        free = kernel.VirtualFree
        free.argtypes, free.restype = (C.c_void_p, C.c_size_t, C.c_ulong), C.c_int
        pages = va_alloc(None, 0x2000, 0x2000, 0x01)  # reserved / inaccessible
        assert pages and va_alloc(pages, 0x1000, 0x1000, 0x04) == pages
        alloc_body = C.string_at(base + 0x10132400, 32)
        partial = bytes(range(16, 32))
        small_rec, _ = payload(partial)
        put(PE(0x01BCB3A0), 'c3')  # CPU registry; not part of this test
        try:
            put(0x10132400, b'\x48\xb8' + struct.pack('<Q', pages + 0x1000) + b'\xc3')
            empty = invoke(PE(0x014C9990), (8, 4, 1, 0, 0x108, 0), (0x27, 0, 0))
            raw = describe(empty + 0x40)
            assert raw and raw['range'] == 32 and raw['buffer'] and raw['layout'] == 2
            assert mem(empty - base + 0x18) == (pages + 0x1000,)
            assert mem(empty - base + 0x58) == (0,)

            put(0x10132400, b'\x48\xb8' + struct.pack('<Q', pages + 0xff0) + b'\xc3')
            clipped = invoke(PE(0x014C9990), (4, 8, 0, small_rec, 8, 0), (0x2d, 0, 0))
            clipped_view = describe(clipped + 0x40)
            assert clipped_view and clipped_view['range'] == 32 and clipped_view['layout'] == 1
            assert gpu_bytes(clipped_view, len(partial)) == partial
            assert mem(clipped - base + 0x58) == (0,)
        finally:
            put(0x10132400, alloc_body)
            assert free(pages, 0, 0x8000)
        print('S4b raw allocation without a seed and short owned seed: no uninitialized CPU read')

        # Exact stock return PC on fallback; false must take the caller's INT 41.
        stock = C.string_at(base + PE(0x014CA270), 17)
        slot = 0x10132510
        setq(slot, 0)
        put(PE(0x014CA270), b'\x48\x8b\x04\x24\x48\xa3' + struct.pack('<Q', base + slot) + b'\x31\xc0\xc3')
        try:
            invoke(PE(0x014C9990), (8, 4, 0, trec2, 8, 0), (0xff, 0x30, 0), trap=PE(0x014C9CC9))
            assert mem(slot) == (base + PE(0x014C9BB9),)
        finally:
            put(PE(0x014CA270), stock)
        assert dll.fixture_live_views(image) == 8

        # ---- S5: retire at the shared destructor join point -----------------------------------
        retire_site = PE(0x002F272C)
        ends = sorted(addr for addr, _ in patches.values())[1:] + [scene + len(code)]
        reject = {a: e - 2 for a, e in zip(sorted(addr for addr, _ in patches.values()), ends)}
        rj = reject[patches[retire_site][0]]
        # A recorder still holding the alias: stock free must be refused (focused UD2).
        assert dll.fixture_retain(image, aux) == 1
        invoke(retire_site, (), (), preload='49bd' + struct.pack('<Q', aux).hex(), trap=rj)
        assert dll.fixture_release(image, aux) == 1 and dll.fixture_release(image, aux) == 0
        for a in (aux, obj2 + 0x40, obj3 + 0x40, aux2, aux3, waux, empty + 0x40, clipped + 0x40):
            assert invoke(retire_site, (), (), preload='49bd' + struct.pack('<Q', a).hex()) == 0xbeef
            assert describe(a) is None
        # a non-native auxiliary replays the stock clear and continues
        put(heap + 0x3f000, b'\x55' * 0x40)
        assert invoke(retire_site, (), (), preload='49bd' + struct.pack('<Q', base + heap + 0x3f000).hex()) == 0xbeef
        assert mem(heap + 0x3f018) == (0,), 'stock store replayed for a foreign auxiliary'
        assert dll.fixture_live_views(image) == 0
        print('S5 retire: leased alias refused (UD2), aliases retired before roots, foreign aux replays stock')
        print('all misc buffer-view thunk fixtures passed on:', name.raw[:n].decode())
    finally:
        remove_handler(token)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dll', type=Path, default=None)
    parser.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--baseline', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    parser.add_argument('--stage', type=Path,
                        default=ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe')
    parser.add_argument('--out', type=Path, default=Path.cwd())
    args = parser.parse_args()
    dll = args.dll or build_dll(args.out)
    run(Elf(args.elf), Image(args.baseline), Image(args.stage), dll.resolve())
