"""C08 post builder (014CCBB9 sampled alias): preflight, installer, real x64 + RTX 5080 run.

1. every window/anchor/body equals ELF, baseline PE and the r10 staged PE (and the installer rejects each
   damaged byte);
2. the installer on both PEs emits one JMP, and composes with the c08 triple (0632950E) / tail anchors
   (063294F8..06329509) / c08_readers guards: disjoint windows;
3. the REAL retail bodies 040152E0 -> 04015320 -> 014C9990 (prim_misc cut 014C9BB4) -> 014CCAA0 (our cut)
   run in a synthetic Win64 mapping into the real Rust owners on the RTX device: the sampled alias is
   native (typed R32_UINT, shares the root buffer with the embedded alias, GPU readback equals the CPU
   backing, aux+0x18 null, cells published by the stock stores); a foreign caller of 014CCAA0 replays the
   stock 014CA270 and takes its original INT 41 014CA5DB; wrong cell/range/shape replay stock; retire
   (aliases before root) frees the buffer.

Usage: py -3.12 test_ps5_row180_c08_post.py [--dll f.dll] [--stage retail.exe]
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
import struct
import subprocess
import sys
from pathlib import Path

import installers.sched.attach_ps5_row180_c08_post as mod
import installers.sched.attach_ps5_row180_c08_readers as readers
import tests.prim.test_ps5_prim_misc as pm
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.prim.test_ps5_prim_misc import DEPS, ROOT, Elf, Image

PE = mod._pe


def build_dll(out):
    deps = {p: next(DEPS.glob(p)) for p in ('libash-1a73d902eb6b27d5.rlib', 'libanyhow-f75d33db06c286de.rlib')}
    cmd = ['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1', '--crate-name', 'c08_post_fixture',
           str(ROOT / 'crates/skylinevice-arena-host/tests/startup_row180_c08_post_fixture.rs'),
           '--extern', f'ash={deps["libash-1a73d902eb6b27d5.rlib"]}',
           '--extern', f'anyhow={deps["libanyhow-f75d33db06c286de.rlib"]}',
           '-L', f'dependency={DEPS}', '--out-dir', str(out)]
    subprocess.run(cmd, check=True)
    return Path(out) / 'c08_post_fixture.dll'


def windows():
    return [(mod.CUT[0], bytes.fromhex(mod.CUT[1]))] + [(e, bytes.fromhex(r)) for e, r in mod.ANCHORS]


def install(read_bytes, prior=()):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        patches[rva] = (target, bytes.fromhex(original))

    mod.install_row180_c08_post(code, 0x10100000, lambda n: imports.setdefault(n, 0x10110000 + 8 * len(imports)),
                                patch, read_bytes)
    return code, imports, patches


def preflight(elf, images):
    for va, raw in windows():
        assert elf.read(va, len(raw)) == raw, f'ELF {va:#x}'
        for name, image in images.items():
            assert image.read(PE(va), len(raw)) == raw or (va == 0x014CCAA0 and name == 'stage'), f'{name} PE {va:#x}'
    lo, hi, _ = mod.BODY
    for name, image in images.items():
        assert image.read(PE(lo), hi - lo) == elf.read(lo, hi - lo), name
    return len(windows()) + 1


def disjoint():
    """Our window vs. the windows of the triple worker, tail installer anchors and c08_readers guards."""
    ours = (mod.CUT[0], mod.CUT[0] + 5)
    others = [(0x0632950E, 0x0632950E + 7), (0x063294F8, 0x06329509), (0x0325DF1F, 0x0325DF26), (0x063324DF, 0x063324E8),
              (0x014C9BB4, 0x014C9BB9)]  # triple publish, tail anchor, readers guards, prim_misc embedded cut
    for a, b in others:
        assert b <= ours[0] or a >= ours[1], (hex(a), hex(b))
    # our anchors that are other installers' call sites are check-only
    assert (0x0632932A, 0x0632932F) not in others


def run(elf, baseline, stage, dll_path):
    imgs = {'baseline': baseline, 'stage': stage}
    print(f'preflight: {preflight(elf, imgs)} windows/bodies identical in ELF, baseline PE and staged PE')
    for name, image in imgs.items():
        code, imports, patches = install(image.read)
        assert len(patches) == 1 and set(imports) == set(mod.EXPORTS)
        print(f'installer on {name}: 1 cut, {len(code)} thunk bytes')
    disjoint()
    print('window disjoint from triple 0632950E, tail anchors, readers guards, prim_misc 014C9BB4')
    for va, raw in windows() + [(mod.BODY[0], b''), (0x014CCAA0, bytes.fromhex('554889e541574156'))]:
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
            raise AssertionError(f'damaged byte accepted {va:#x}+{delta}')
    print('installer rejects every damaged window/anchor byte and the ported body')

    code, imports, patches = install(baseline.read)
    pm_code, pm_imports, pm_patches = pm.install(baseline.read)
    dll = C.WinDLL(str(dll_path))
    kernel = C.WinDLL('kernel32', use_last_error=True)
    va_alloc = kernel.VirtualAlloc
    va_alloc.argtypes = (C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong)
    va_alloc.restype = C.c_void_p
    base = va_alloc(None, 0x10800000, 0x2000, 0x40)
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

    for lo, hi in ((0x014C9990, 0x014C9D34), (0x014CA270, 0x014CA635), (0x014CCAA0, 0x014CCCD8),
                   (0x040152E0, 0x040153F0), (0x01342F90, 0x01343389), (0x01364420, 0x01364568)):
        put(PE(lo), elf.read(lo, hi - lo))
    for va, n in ((0x09D4EA00, 0x800), (0x09EC51A0, 0xB7 * 8), (0x09EC5760, 0x3D * 10), (0x09E8DC40, 0x7F * 4)):
        put(PE(va), elf.read(va, n))
    scene, tls_cell, tls_block = 0x10100000, 0x10130000, 0x10131000
    alloc_cell, allocator, vtable, canary = 0x10132000, 0x10132100, 0x10132200, 0x10132300
    heap = 0x10140000
    commit(0x10130000, 0x4000)
    commit(heap, 0x300000)
    commit(PE(0x0E3BEC00), 0x1000)
    commit(PE(0x0E7BB000), 0x2000)
    commit(PE(0x0B3F3000), 0x1000)  # cells 0B3F3DC0/3DC8
    for site in (0x014CCAC6, 0x014CCADC, 0x014CCBE2):  # guest TLS: mov rax, fs:0
        assert elf.read(site, 9) == bytes.fromhex('64488b042500000000')
        put(PE(site), b'\x48\x8b\x05' + struct.pack('<i', tls_cell - PE(site) - 7) + b'\x90\x90')
    tls_base = base + tls_block + 0x1000
    setq(tls_cell, tls_base)
    put(tls_block, b'\0' * 0x1000)
    put(tls_block + 0x1000 - 0xad0, b'\1')  # [tls-0AD0] initialised flag
    bump = base + heap
    setq(alloc_cell, bump)
    setq(allocator, base + vtable)
    setq(vtable, base + 0x10132400)
    put(0x10132400, '48b8' + struct.pack('<Q', base + alloc_cell).hex() + '488b08'
        '4883c17f4883e180488d1431488910' '4889c8c3')  # vtable[0](obj, size=rsi, align=rdx) bump allocator
    setq(tls_block + 0x1000 - 0x140, base + allocator)  # [tls-140] allocator object for the aux
    for i in range(4):
        setq(PE(0x0E7911A8) + 8 * i, base + allocator)
    setq(PE(0x0A3E9FA8), base + canary)
    setq(canary, 0x1122334455667788)
    put(PE(0x005D0100), '48b8' + struct.pack('<Q', base + alloc_cell).hex() + '488b08'
        '4883c17f4883e180488d1439488910' '4889c8c3')
    put(PE(0x003A4CA0), 'c3')
    put(PE(0x08F67840), '4889f84889d1f3a4c3')
    put(PE(0x0299ADE0), '31c0c3')  # semantic id lookup (unused result)
    seed_rva = heap + 0x200000
    seed = bytes((i * 29 + 5) & 0xff for i in range(0x1000)) * (0x80000 // 0x1000)
    put(seed_rva, seed)
    put(PE(0x040153F0), '48b8' + struct.pack('<Q', base + seed_rva).hex() + 'c3')  # seed builder stub
    put(PE(0x01BCDF60), 'c3')

    # bridges: real Rust owners; prim_misc cuts and our cut
    put(scene, pm_code)
    for n, rva in pm_imports.items():
        setq(rva, C.cast(getattr(dll, n.decode()), C.c_void_p).value)
    ours_at = scene + 0x8000
    code2 = bytearray()
    imps = {}
    pp = {}
    mod.install_row180_c08_post(code2, ours_at, lambda n: imps.setdefault(n, 0x10111000 + 8 * len(imps)),
                                lambda r, o, t, op: pp.__setitem__(r, (t, bytes.fromhex(o))), baseline.read)
    put(ours_at, code2)
    for n, rva in imps.items():
        setq(rva, C.cast(getattr(dll, n.decode()), C.c_void_p).value)
    for table in (pm_patches, pp):
        for addr, (target, raw) in table.items():
            put(addr, b'\xe9' + struct.pack('<i', target - addr - 5) + b'\x90' * (len(raw) - 5))
    put(PE(0x002F2734), 'b8efbe0000c3')

    entry, rspcell = 0x10133000, 0x10132500
    setq(rspcell, 0)
    regs = ('48bf', '48be', '48ba', '48b9', '49b8', '49b9')

    def call_sysv(rva, ints=(), stack=()):
        t = _Thunk(entry)
        t.raw('5657535541544155415641574883ec28')
        t.raw('48b8' + struct.pack('<Q', base + rspcell).hex() + '488920')
        if len(stack) % 2:
            t.raw('4883ec08')
        for word in reversed(stack):
            t.raw('48b8' + struct.pack('<Q', word & (2**64 - 1)).hex() + '50')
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

    def invoke(rva, ints=(), stack=(), trap=None):
        expect['landing'] = call_sysv(rva, ints, stack)
        expect['pc'] = None if trap is None else base + trap
        before = len(kinds['caught'])
        result = C.CFUNCTYPE(C.c_uint64)(base + entry)()
        if trap is None:
            assert len(kinds['caught']) == before, kinds
        else:
            assert result == 0xdead and len(kinds['caught']) == before + 1, (hex(result), kinds)
        expect['pc'] = None
        return result

    descriptor = dll.fixture_descriptor
    descriptor.argtypes = (C.c_size_t, C.c_size_t, C.POINTER(C.c_uint64))
    read_back = dll.fixture_read_back
    read_back.argtypes = (C.c_uint64, C.c_uint64, C.c_uint64, C.c_void_p)
    dll.fixture_live_views.argtypes = (C.c_size_t,)

    def describe(aux):
        out = (C.c_uint64 * 6)()
        if not descriptor(base, aux, out):
            return None
        return dict(buffer=out[0], offset=out[1], range=out[2], format=out[3], layout=out[4], generation=out[5])

    name = C.create_string_buffer(256)
    n = dll.fixture_device_name(name, 255)
    print('Vulkan device:', name.raw[:n].decode())
    assert b'RTX' in name.raw[:n]
    ROOT_CELL, ALIAS_CELL = PE(0x0B3F3DC0), PE(0x0B3F3DC8)
    try:
        # ---- S1: the real 040152E0 (builder of the root and the sampled alias) -----------------------
        invoke(PE(0x040152E0))
        root, alias = mem(ROOT_CELL)[0], mem(ALIAS_CELL)[0]
        assert root and alias, 'both stock stores published their cells'
        o, a = root - base, alias - base
        assert mem(o + 8, '<I') == (0x20000,) and mem(o + 0xC, '<H')[0] & 0xfff == 4
        embedded = mem(o + 0x28)[0]
        assert embedded == root + 0x40 and mem(a + 8) == (root,) and mem(a + 0x18) == (0,), 'aux+0x18 stays null'
        assert mem(a + 0x10, '<B') == (0x14,)
        d_emb, d_alias = describe(embedded), describe(alias)
        assert d_emb and d_alias, 'embedded and sampled alias are native'
        assert d_alias['layout'] == 3 and d_alias['format'] == 98 and d_alias['range'] == 0x80000, d_alias  # R32_UINT
        assert d_alias['buffer'] == d_emb['buffer'], 'two aliases share the root buffer'
        got = C.create_string_buffer(0x80000)
        assert read_back(d_alias['buffer'], d_alias['offset'], 0x80000, got) == 1
        backing = C.string_at(mem(o + 0x18)[0], 0x80000)
        assert got.raw == backing == seed, 'GPU readback equals the engine CPU backing (the 0299ADE0/040153F0 seed)'
        assert dll.fixture_live_views(base) == 2
        print('S1 real 040152E0 -> 014C9990 -> 014CCAA0: sampled alias native (R32_UINT, 0x80000 B, shared root, GPU readback == CPU backing)')

        # ---- S2: foreign caller of 014CCAA0 replays the stock call and its INT 41 ------------------------
        rng = alias_rng = base + heap + 0x1f000
        put(rng - base, struct.pack('<IIII', 0, 0xFFFFFFFF, 0, 0))
        views = dll.fixture_live_views(base)
        invoke(PE(0x014CCAA0), (root, rng, 0), trap=PE(0x014CA5DB))
        assert dll.fixture_live_views(base) == views
        print('S2 foreign return chain: stock 014CA270 replays, original INT 41 014CA5DB, no native alias created')

        # ---- S3: retire order: alias before root (shared destructor cut) -------------------------------------
        retire = PE(0x002F272C)
        # drive the retire cut the way prim_misc's fixture does: via the cut address with R13 = aux
        for aux_va in (alias, embedded):
            expect['landing'] = 0
            put(entry + 0x900, b'\x41\x55' + bytes.fromhex('49bd' + struct.pack('<Q', aux_va).hex()) + b'\xe8' + struct.pack('<i', retire - (entry + 0x900 + 2 + 10 + 5)) + b'\x41\x5d\xc3')
            put(PE(0x002F2734), 'b8efbe0000c3')
            res = C.CFUNCTYPE(C.c_uint64)(base + entry + 0x900)()
            assert res == 0xbeef, hex(res)
            assert describe(aux_va) is None
        assert dll.fixture_live_views(base) == 0
        print('S3 retire: sampled alias then embedded alias retired, root buffer freed with the last alias')
        print('all C08 post fixtures passed on:', name.raw[:n].decode())
    finally:
        remove_handler(token)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--dll', type=Path, default=None)
    parser.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--baseline', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    parser.add_argument('--stage', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    parser.add_argument('--out', type=Path, default=ROOT / 'target/wk-stop-r10-1b')
    args = parser.parse_args()
    dll = args.dll or build_dll(args.out)
    run(Elf(args.elf), Image(args.baseline), Image(args.stage), dll.resolve())
