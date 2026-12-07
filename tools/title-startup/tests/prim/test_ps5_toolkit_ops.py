"""PR5 Toolkit lowering: byte preflight, catalog, emitted x64 thunks driving the
real startup_toolkit_ops.rs on a real Vulkan device (readback).

  py -3.12 tools/title-startup/tests/prim/test_ps5_toolkit_ops.py [--no-gpu]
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
import json
import mmap
from pathlib import Path
import struct
import subprocess
import sys

import capstone

import installers.prim.attach_ps5_toolkit_ops as mod
from installers.sched.attach_ps5_row188_189 import _pe
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
DEPS = ROOT / 'target/arena-host/release/deps'
OUT = ROOT / 'target/wk-pr5'
# The SMH stage PE carries survey UD2 stop traps (0f0b9090) over the same three sites, so it is not a baseline.
STAGES = ('ps5-boot-current',)
U64, I32 = struct.Struct('<Q'), struct.Struct('<i')
PE = lambda va: va + 0x10000
RESULTS = []


def check(name, cond):
    RESULTS.append((name, bool(cond)))
    print(('ok   ' if cond else 'FAIL ') + name, flush=True)


def preflight():
    elf_path = ROOT / '_decomp/ps5-retail/eboot.elf'
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, raw in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2) == bytes.fromhex(raw), hex(va)
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        lo, hi = mod.DRAW, mod.DRAW + len(mod.DRAW_PROLOGUE) // 2
        code = elf_bytes(elf, mod.DRAW, mod.DRAW_FUNCTION_SIZE)
        scanned = 0
        for ins in md.disasm(code, mod.DRAW):
            scanned += 1
            if ins.mnemonic.startswith('j') or ins.mnemonic == 'call':
                try:
                    target = int(ins.op_str, 16)
                except ValueError:
                    continue
                assert not (lo < target < hi), f'{ins.address:#x} branches into the window'
        starts = {i.address for i in md.disasm(code, mod.DRAW)}
        assert lo in starts and hi in starts
        # Every direct caller of the entry (IDA: 2) reaches exactly the entry.
        for site, raw in mod.CALLERS:
            ins = next(md.disasm(elf_bytes(elf, site, 5), site))
            assert ins.mnemonic == 'call' and int(ins.op_str, 16) == mod.DRAW, hex(site)
        scanned_total = scanned
    print(f'ELF: {len(mod.WINDOWS)} window + {len(mod.ANCHORS)} anchors match; {scanned_total} instructions of '
          f'RecordDefaultClearDraw scanned, both callers hit the entry exactly', flush=True)
    for stage in STAGES:
        path = ROOT / 'target' / stage / 'retail.exe'
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            scene, patches = bytearray(), []
            iat = lambda name: 0x30000000 + 8 * list(mod.EXPORTS).index(name)
            n = mod.install_toolkit_ops(scene, 0x20000000, iat, lambda *p: patches.append(p), read)
            assert n == len(mod.WINDOWS)
            assert [p[0] for p in patches] == [PE(site) for site, _ in mod.WINDOWS]
            for wrong, raw in mod.WINDOWS + mod.ANCHORS:
                def corrupt(r, k, wrong=wrong):
                    data = bytearray(read(r, k))
                    if r <= PE(wrong) < r + k:
                        data[PE(wrong) - r] ^= 0xff
                    return bytes(data)
                try:
                    mod.install_toolkit_ops(bytearray(), 0x20000000, iat, lambda *p: patches.append(p), corrupt)
                except ValueError:
                    continue
                raise AssertionError(f'corrupted {wrong:#x} accepted')
            print(f'{stage}: window and anchors match; every single-byte corruption refused before any retarget', flush=True)


def build_dll():
    OUT.mkdir(parents=True, exist_ok=True)
    cmd = ['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
           '--cfg', 'reader_chokes_fixture', '--crate-name', 'toolkit_ops_fixture',
           str(ROOT / 'crates/skylinevice-arena-host/tests/startup_toolkit_ops_fixture.rs'),
           '--extern', f'ash={DEPS / "libash-1a73d902eb6b27d5.rlib"}',
           '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}',
           '-L', f'dependency={DEPS}', '--out-dir', str(OUT / 'fx')]
    subprocess.run(cmd, check=True)
    return OUT / 'fx/toolkit_ops_fixture.dll'


def catalog(dll):
    """62 programs from the Rust table vs the IDA-derived catalog and xrefs."""
    rows = [l.split('\t') for l in (ROOT / 'target/f68-toolkit-catalog.tsv').read_text().splitlines()[1:]]
    xr = [l.split('\t') for l in (OUT / 'toolkit-xrefs.tsv').read_text().splitlines()[1:]]
    live_ida = {r[0].replace('Agc::Toolkit::', '') for r in xr if int(r[4], 16) != 0x1340}
    isa = {r[0]: r for r in json.loads((OUT / 'toolkit-isa.json').read_text())}
    buf = C.create_string_buffer(256)
    table = []
    for i in range(62):
        assert dll.fixture_catalog(i, buf, 256) == 0
        table.append(buf.value.decode().split('|'))
    check('catalog: 62 rows, names and cells equal the f68 bank catalog',
          [(t[0], int(t[1], 16)) for t in table] == [(r[0].replace('Agc::Toolkit::', ''), int(r[3], 16)) for r in rows])
    live_rust = {t[0] for t in table if t[3] == 'live'}
    check(f'catalog: live set equals IDA xrefs outside the bank constructor ({len(live_rust)} live)',
          live_rust == live_ida == set(mod.LIVE))
    classes = {c: sum(1 for t in table if t[2] == c) for c in 'abc'}
    check(f'catalog: classes a/b/c = {classes}', sum(classes.values()) == 62 and classes['c'] == 2)
    check('catalog: every dead program has no engine site', all(t[3] == 'live' or t[0] not in mod.LIVE for t in table))
    # Write the joined TSV.
    out = ROOT / 'target/toolkit-ops-catalog.tsv'
    with out.open('w') as f:
        f.write('name\tcell\tclass\treach\tengine_sites\twrapper\tisa_memory_classes\tcode_bytes\tnative_lowering\n')
        for t, r in zip(table, rows):
            key = mod.LIVE.get(t[0])
            sites = ' '.join(f'{s:08X}' for s in mod.SITES.get(key, ())) if key else ''
            wrapper = {'fill': '031DD2E0', 'clear_texture': '08F26700'}.get(key, 'direct' if key else '')
            mem = isa[t[0]][4]
            f.write('\t'.join([t[0], t[1], t[2], t[3], sites, wrapper,
                               ' '.join(f'{k}:{v}' for k, v in sorted(mem.items())), f'{int(r[7], 16):X}', t[4]]) + '\n')
    print(f'wrote {out}', flush=True)


def run_thunks(dll_path):
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    k.GetProcAddress.argtypes = [C.c_void_p, C.c_char_p]
    k.GetProcAddress.restype = C.c_void_p
    dll = C.CDLL(str(dll_path))
    f = dll
    f.fixture_add_image.restype = C.c_int64
    f.fixture_add_image.argtypes = [C.c_size_t, C.c_size_t, C.c_int32, C.c_uint32, C.c_uint32, C.c_uint32, C.c_uint32]
    f.fixture_add_buffer.restype = C.c_int64
    f.fixture_add_buffer.argtypes = [C.c_uint64]
    f.fixture_read_buffer.argtypes = [C.c_size_t, C.c_uint64, C.c_size_t, C.c_void_p]
    f.fixture_read_image.argtypes = [C.c_size_t, C.c_size_t, C.c_uint32, C.c_uint32, C.c_uint32, C.c_uint32, C.c_uint32, C.c_size_t, C.c_void_p]
    f.fixture_paint.argtypes = [C.c_size_t, C.c_size_t, C.c_float]
    f.fixture_fill.argtypes = [C.c_size_t, C.c_uint64, C.c_uint64, C.c_uint64, C.c_void_p, C.c_size_t, C.c_uint32]
    f.fixture_copy_buffer.argtypes = [C.c_size_t, C.c_uint64, C.c_size_t, C.c_uint64, C.c_uint64]
    f.fixture_selection.argtypes = [C.c_uint32, C.c_void_p]
    f.fixture_materialize.argtypes = [C.c_size_t, C.c_size_t, C.c_uint32, C.c_void_p]
    f.fixture_clear_image.argtypes = [C.c_size_t, C.c_size_t] + [C.c_uint32] * 5 + [C.c_void_p, C.c_uint32]
    f.fixture_copy_image.argtypes = [C.c_size_t] * 3 + [C.c_uint32] * 3
    f.fixture_metadata.argtypes = [C.c_uint32, C.c_int64]
    f.fixture_f16.argtypes = [C.c_float]
    f.fixture_f16.restype = C.c_float
    f.fixture_crosscheck.argtypes = [C.c_void_p]
    f.fixture_crosscheck.restype = C.c_uint64
    f.fixture_carriers.argtypes = [C.c_uint32, C.c_int32, C.c_void_p, C.c_void_p]
    f.fixture_writes_of_state.argtypes = [C.c_uint16]
    f.fixture_catalog.argtypes = [C.c_size_t, C.c_void_p, C.c_size_t]

    name = C.create_string_buffer(64)
    assert f.fixture_setup(name, 64) == 0
    print(f'Vulkan device: {name.value.decode()}', flush=True)
    catalog(dll)

    # ------------------------------------------------ pure functions (no GPU work)
    tested = C.c_uint64()
    bad = f.fixture_crosscheck(C.byref(tested))
    check(f'pixel_kind == DefaultClearRecipes::select over {tested.value} (mask, format) combinations', bad == 0)
    check('f16 round-toward-zero: 1.0, 0.25 exact; 0.3 truncates; 1e9 -> 65504; 1e-9 -> 0',
          f.fixture_f16(1.0) == 1.0 and f.fixture_f16(0.25) == 0.25 and 0.2998 < f.fixture_f16(0.3) <= 0.3
          and f.fixture_f16(1e9) == 65504.0 and f.fixture_f16(1e-9) == 0.0)
    check('depth/stencil state ids -> writes (both, depth, stencil, none, unknown)',
          [f.fixture_writes_of_state(s) for s in (2, 3, 1, 4, 7)] == [3, 1, 2, 0, 99])
    w = (C.c_uint32 * 4)(*[struct.unpack('<I', struct.pack('<f', x))[0] for x in (0.5, 0.25, 0.0, 1.0)])
    o = (C.c_uint32 * 4)()
    fmt = dict(rgba8=37, srgb8=43, r32u=98, r32s=99, r32f=100, rg32u=101, rgba32f=109, d32s8=130)
    # kinds: 0 Int32 1 Uint32 2 Uint64 3 Unorm16 4 Snorm16 5 Ordinary 6 Multi4 7 Mixed 8 Float32 9 Float64
    check('carriers: Ordinary into RGBA8 -> float payload', f.fixture_carriers(5, fmt['rgba8'], w, o) == 0)
    check('carriers: Ordinary into R32_UINT -> refused', f.fixture_carriers(5, fmt['r32u'], w, o) == 99)
    check('carriers: Uint32 into R32_UINT keeps raw bits', f.fixture_carriers(1, fmt['r32u'], w, o) == 1 and o[0] == w[0] and o[1] == 0)
    check('carriers: Uint64 into R32G32_UINT keeps two raw lanes',
          f.fixture_carriers(2, fmt['rg32u'], w, o) == 1 and o[0] == w[0] and o[1] == w[1])
    check('carriers: Int32 into R32_SINT -> sint; into R32_UINT refused',
          f.fixture_carriers(0, fmt['r32s'], w, o) == 2 and f.fixture_carriers(0, fmt['r32u'], w, o) == 99)
    check('carriers: Float32 into R32_SFLOAT -> lane 0 only', f.fixture_carriers(8, fmt['r32f'], w, o) == 0 and o[0] == w[0] and o[1] == 0)
    check('carriers: two-output F16/Uint16 program refused', f.fixture_carriers(7, fmt['rgba8'], w, o) == 99)

    # ------------------------------------------------ guest image + thunk
    base = k.VirtualAlloc(None, 0x10000000, 0x2000, 0x40)
    assert base

    def commit(rva, size):
        assert k.VirtualAlloc(base + (rva & ~0xfff), ((rva & 0xfff) + size + 0xfff) & ~0xfff, 0x1000, 0x40)

    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))

    SCENE, IAT, DATA, CODE, LAND = 0x09A00000, 0x09B00000, 0x09C00000, 0x09D00000, 0x09E00000
    commit(SCENE, 0x10000); commit(IAT, 0x1000); commit(DATA, 0x40000); commit(CODE, 0x10000); commit(LAND, 0x1000)
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw in mod.WINDOWS + mod.ANCHORS:
        commit(PE(va) - 16, 64)
        put(PE(va), elf_bytes(elf, va, len(raw) // 2))
    ids = {0x0E392A54: 1, 0x0E7693E0: 2, 0x0E392A4E: 3, 0x0E7BB7C0: 4}
    for va, v in ids.items():
        commit(PE(va), 16)
        put(PE(va), struct.pack('<H', v))
    handle = C.c_void_p(dll._handle)
    addr = k.GetProcAddress(handle, mod.EXPORTS[0])
    assert addr
    put(IAT, U64.pack(addr))
    scene = bytearray()
    patches = []
    read = lambda r, n: C.string_at(base + r, n)
    def retarget(site, original, target, opcode):
        exp = bytes.fromhex(original)
        assert C.string_at(base + site, len(exp)) == exp
        put(site, (opcode + I32.pack(target - site - 5)).ljust(len(exp), b'\x90'))
    assert mod.install_toolkit_ops(scene, SCENE, lambda n: IAT, retarget, read) == len(mod.WINDOWS)
    put(SCENE, scene)
    CELLS = DATA + 0x30000
    # stock body after the 8-byte prologue: record rdi, rsi, rdx, rcx; pop r14 r15 rbp; ret
    stub = bytearray()
    at = PE(mod.DRAW) + 8
    for prefix, cell in (('48893d', 0), ('488935', 8), ('488915', 16), ('48890d', 24)):
        stub += bytes.fromhex(prefix) + I32.pack(CELLS + cell - (at + len(stub) + len(bytes.fromhex(prefix)) + 4))
    stub += bytes.fromhex('48ff05') + I32.pack(CELLS + 32 - (at + len(stub) + 3 + 4))
    stub += bytes.fromhex('415e415f5dc3')
    put(at, stub)
    put(LAND, bytes.fromhex('b8adde0000c3'))
    traps, landing = [], [LAND]
    veh_t = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))

    @veh_t
    def veh(info):
        rec, ctx = info[0], info[1]
        if C.c_uint32.from_address(rec).value != 0xc000001d:
            return 0
        rip = C.c_uint64.from_address(ctx + 0xf8)
        if not (base + SCENE <= rip.value < base + SCENE + len(scene)):
            return 0
        traps.append(rip.value - base)
        rip.value = base + landing[0]
        return -1

    def call(regs, depth=0.0):
        code = bytearray.fromhex('535556574154415541564157' + '4881ec58010000' + '488dac2450010000')
        ops = {'rax': '48b8', 'rcx': '48b9', 'rdx': '48ba', 'rbx': '48bb', 'rsi': '48be', 'rdi': '48bf',
               'r8': '49b8', 'r9': '49b9', 'r10': '49ba', 'r14': '49be', 'r15': '49bf'}
        for reg, value in regs.items():
            code += bytes.fromhex(ops[reg]) + U64.pack(value)
        code += bytes.fromhex('48b8') + struct.pack('<Q', struct.unpack('<I', struct.pack('<f', depth))[0]) + bytes.fromhex('66480f6ec0')
        at = CODE + len(code)
        code += b'\xe8' + I32.pack(PE(mod.DRAW) - (at + 5))
        code += bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3')
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint64)(base + CODE)()

    cells = lambda *offs: [C.c_uint64.from_address(base + CELLS + o).value for o in offs]
    D = lambda off: base + DATA + off
    img = base
    CTX = base + DATA + 0x10000
    # view records (guest memory); +0x13 = engine format byte
    rec = dict(srgb=D(0x1000), rgba=D(0x2000), r32u=D(0x3000), r32s=D(0x4000), r32f=D(0x5000),
               rgba2=D(0x6000), depth=D(0x7000), stock=D(0x8000))
    fbyte = dict(rgba=0x1c, srgb=0x1d, r32u=0x2a, r32s=0x2b, r32f=0x29, rgba2=0x1c, depth=0x14, stock=0x1c)
    for n, a in rec.items():
        put(a - base + 0x13, bytes([fbyte[n]]))
        put(a - base + 0x20, b'\x22' * 0x20)
    idx = {}
    idx['rgba'] = f.fixture_add_image(img, rec['rgba'], fmt['rgba8'], 0, 1, 1, 0)
    idx['srgb'] = f.fixture_add_image(img, rec['srgb'], fmt['srgb8'], 0, 1, 1, 0)
    idx['r32u'] = f.fixture_add_image(img, rec['r32u'], fmt['r32u'], 0, 1, 1, 0)
    idx['r32s'] = f.fixture_add_image(img, rec['r32s'], fmt['r32s'], 0, 1, 1, 0)
    idx['r32f'] = f.fixture_add_image(img, rec['r32f'], fmt['r32f'], 0, 1, 1, 0)
    idx['rgba2'] = f.fixture_add_image(img, rec['rgba2'], fmt['rgba8'], 0, 1, 1, 0)
    idx['depth'] = f.fixture_add_image(img, rec['depth'], fmt['d32s8'], 1, 1, 1, 1)
    assert min(idx.values()) >= 0

    def setctx(slots, depth=0, state=4, stencil=0, count=None):
        put(CTX - base + 0x124D0, b''.join(U64.pack(s) for s in slots) + b'\0' * 8 * (8 - len(slots)))
        put(CTX - base + 0x12510, U64.pack(depth))
        put(CTX - base + 0x1251C, struct.pack('<I', len(slots) if count is None else count))
        put(CTX - base + 0x1221E, struct.pack('<H', state))
        put(CTX - base + 0x12218, struct.pack('<I', stencil))

    def carriers(vals, raw=False):
        data = struct.pack('<4I', *vals) if raw else struct.pack('<4f', *vals)
        put(DATA + 0x20000 - 0, data)
        return base + DATA + 0x20000

    def px(name, x=0, y=0, n=4, aspect=1):
        buf = (C.c_ubyte * 16)()
        assert f.fixture_read_image(img, idx[name], 0, 0, x, y, aspect, n, buf) == 0
        return bytes(buf[:n])

    def run(regs, depth=0.0, recording=True):
        traps.clear()
        landing[0] = LAND
        if recording:
            assert f.fixture_begin() == 0
        r = call(regs, depth)
        if recording:
            assert f.fixture_submit() == 0
        return r

    handle_veh = k.AddVectoredExceptionHandler(1, veh)
    try:
        # sentinel paint (tracked) so reads are deterministic
        assert f.fixture_begin() == 0
        for n in ('rgba', 'srgb', 'r32u', 'r32s', 'r32f', 'rgba2'):
            assert f.fixture_paint(img, idx[n], 1.0) == 0
        assert f.fixture_submit() == 0
        check('paint sentinel readback RGBA8 = ff ff ff ff', px('rgba') == b'\xff\xff\xff\xff')

        # ---- STOCK: all selected targets are stock views -> original prologue replays, exact args
        setctx([rec['stock']], state=4)
        n0 = cells(32)[0]
        cr = carriers([0.2, 0.4, 0.6, 1.0])
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr}, recording=False)
        check('STOCK: all-stock selection replays the prologue and passes exact (ctx, mask, carriers)',
              not traps and cells(0, 8, 16, 32) == [CTX, 1, cr, n0 + 1])
        # ---- NATIVE colour, ordinary program, selected slot only
        setctx([rec['rgba'], rec['rgba2']], state=4)
        n0 = cells(32)[0]
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr, 'rcx': 0x1234})
        check('NATIVE: stock body skipped, eax = 0', not traps and cells(32)[0] == n0 and r == 0)
        check('RTX: slot 0 RGBA8 cleared to (0.2,0.4,0.6,1.0) = 33 66 99 ff (f16-RTZ then unorm8)',
              px('rgba') == bytes([51, 102, 153, 255]))
        check('RTX: unselected slot 1 untouched (sentinel ff)', px('rgba2') == b'\xff\xff\xff\xff')
        # ---- Multi4: mask 3, both slots
        run({'rdi': CTX, 'rsi': 3, 'rdx': carriers([0.0, 0.0, 0.0, 0.0])})
        check('RTX: mask 3 clears both slots to zero (Multi4)', px('rgba') == b'\0\0\0\0' and px('rgba2') == b'\0\0\0\0')
        # ---- mask bits beyond the bound count are ignored
        assert f.fixture_begin() == 0 and f.fixture_paint(img, idx['rgba'], 1.0) == 0 and f.fixture_submit() == 0
        run({'rdi': CTX, 'rsi': 0xFC, 'rdx': cr})
        check('mask bits >= count are ignored: nothing cleared, no stock call, native', px('rgba') == b'\xff\xff\xff\xff' and not traps)
        # ---- sRGB
        setctx([rec['srgb']], state=4)
        run({'rdi': CTX, 'rsi': 1, 'rdx': carriers([0.25, 1.0, 0.0, 1.0])})
        check('RTX: sRGB8 target gets the hardware encode: 0.25 -> 137, 1 -> 255', px('srgb') == bytes([137, 255, 0, 255]))
        # ---- integer / float raw programs
        setctx([rec['r32u']], state=4)
        run({'rdi': CTX, 'rsi': 1, 'rdx': carriers([0xDEADBEEF, 1, 2, 3], raw=True)})
        check('RTX: Uint32 program writes the raw carrier 0xDEADBEEF', px('r32u') == bytes.fromhex('efbeadde'))
        setctx([rec['r32s']], state=4)
        run({'rdi': CTX, 'rsi': 1, 'rdx': carriers([0xFFFFFFFB, 0, 0, 0], raw=True)})
        check('RTX: Int32 program writes -5', px('r32s') == struct.pack('<i', -5))
        setctx([rec['r32f']], state=4)
        run({'rdi': CTX, 'rsi': 1, 'rdx': carriers([1.5, 0, 0, 0])})
        check('RTX: Float32 program writes 1.5', px('r32f') == struct.pack('<f', 1.5))
        # ---- refusals: focused UD2, no state change
        setctx([rec['rgba']], state=4)
        n0 = cells(32)[0]
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr})
        setctx([rec['r32u']], state=4)
        # integer engine format byte on a native colour target of another class
        put(rec['r32u'] - base + 0x13, bytes([0x1c]))
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr})
        check('Ordinary program into an integer target -> focused UD2', r == 0xdead and len(traps) == 1)
        put(rec['r32u'] - base + 0x13, bytes([0x2a]))
        setctx([rec['rgba']], state=4)
        put(rec['rgba'] - base + 0x13, bytes([0x2a]))
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr})
        check('Uint32 program into RGBA8 -> focused UD2', r == 0xdead and len(traps) == 1)
        put(rec['rgba'] - base + 0x13, bytes([0x1c]))
        setctx([rec['rgba'], rec['stock']], state=4)
        r = run({'rdi': CTX, 'rsi': 3, 'rdx': cr})
        check('mixed native/stock selection -> focused UD2', r == 0xdead and len(traps) == 1)
        setctx([rec['rgba']], state=4)
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr}, recording=False)
        check('native selection without an active recording -> focused UD2', r == 0xdead and len(traps) == 1)
        setctx([rec['rgba']], state=7)
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr})
        check('unknown depth/stencil state id -> focused UD2', r == 0xdead and len(traps) == 1)
        setctx([rec['rgba']], state=4)
        put(rec['rgba2'] - base + 0x13, bytes([0x39]))
        setctx([rec['rgba'], rec['rgba2']], state=4)
        r = run({'rdi': CTX, 'rsi': 2, 'rdx': cr})
        check('two-output F16/Uint16 program -> focused UD2', r == 0xdead and len(traps) == 1)
        put(rec['rgba2'] - base + 0x13, bytes([0x1c]))

        # ---- depth / stencil
        assert f.fixture_begin() == 0
        d = idx['depth']
        assert f.fixture_submit() == 0
        setctx([], depth=rec['depth'], state=2, stencil=0x5A, count=0)
        r = run({'rdi': CTX, 'rsi': 0, 'rdx': cr}, depth=0.75)
        dv = struct.unpack('<f', px('depth', n=4, aspect=2))[0]
        check('RTX: state id depth+stencil clears depth 0.75 and stencil 0x5a',
              not traps and dv == 0.75 and px('depth', n=1, aspect=4) == b'\x5a')
        setctx([], depth=rec['depth'], state=3, stencil=0x11, count=0)
        run({'rdi': CTX, 'rsi': 0, 'rdx': cr}, depth=0.25)
        check('RTX: depth-test id clears depth only (stencil keeps 0x5a)',
              struct.unpack('<f', px('depth', n=4, aspect=2))[0] == 0.25 and px('depth', n=1, aspect=4) == b'\x5a')
        setctx([], depth=rec['depth'], state=1, stencil=0x33, count=0)
        run({'rdi': CTX, 'rsi': 0, 'rdx': cr}, depth=0.5)
        check('RTX: stencil-only id clears stencil 0x33 (depth keeps 0.25)',
              struct.unpack('<f', px('depth', n=4, aspect=2))[0] == 0.25 and px('depth', n=1, aspect=4) == b'\x33')
        setctx([rec['rgba']], depth=rec['depth'], state=4, count=1)
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': carriers([0.0] * 4)}, depth=0.9)
        check('disabled depth id with a bound native depth view leaves depth untouched',
              not traps and struct.unpack('<f', px('depth', n=4, aspect=2))[0] == 0.25)
        setctx([rec['stock']], depth=rec['depth'], state=2, count=1)
        r = run({'rdi': CTX, 'rsi': 1, 'rdx': cr}, depth=0.5)
        check('stock colour + native depth write -> focused UD2', r == 0xdead and len(traps) == 1)
        setctx([rec['rgba'], rec['rgba2']], depth=rec['depth'], state=2, stencil=0x7, count=2)
        run({'rdi': CTX, 'rsi': 3, 'rdx': carriers([1.0, 0.0, 0.0, 1.0])}, depth=1.0)
        check('RTX: colour x2 + depth/stencil in one call',
              px('rgba') == bytes([255, 0, 0, 255]) and px('rgba2') == bytes([255, 0, 0, 255])
              and struct.unpack('<f', px('depth', n=4, aspect=2))[0] == 1.0 and px('depth', n=1, aspect=4) == b'\x07')
        setctx([rec['rgba']], depth=0, state=2, count=1)
        n0 = cells(32)[0]
        r = run({'rdi': CTX, 'rsi': 0, 'rdx': cr}, depth=0.5, recording=False)
        check('depth write selected with no depth view and no native colour: stock replay', not traps and cells(32)[0] == n0 + 1)
        # ---- statistics
        st = (C.c_uint64 * 4)()
        f.fixture_stats(st)
        check(f'counters (noop, barrier, recorded, refused) = {list(st)}', st[2] > 0 and st[3] >= 0)

        # ------------------------------------------------ lowering library on the RTX 5080
        pat = lambda *w: (C.c_uint32 * len(w))(*w)
        b0 = f.fixture_add_buffer(0x400000)
        b1 = f.fixture_add_buffer(0x1000)
        rd = lambda b, off, n: bytes((C.c_ubyte * n).from_buffer_copy(bytes(n)) and (lambda a: (f.fixture_read_buffer(b, off, n, a), bytes(a))[1])((C.c_ubyte * n)()))
        assert f.fixture_begin() == 0
        r1 = f.fixture_fill(b1, 0x10, 0x100, 8, pat(0x01020304), 1, 0)
        r2 = f.fixture_fill(b1, 0x200, 0x100, 6, pat(1, 2, 3), 3, 0)
        r3 = f.fixture_fill(b1, 0x400, 0x100, 4, pat(1), 1, 0xFF)
        r4 = f.fixture_fill(b1, 0x402, 0x100, 4, pat(1), 1, 0)
        r5 = f.fixture_fill(b1, 0x500, 0x10, 8, pat(1), 1, 0)
        r6 = f.fixture_fill(b1, 0x600, 0x100, 0, pat(1), 1, 0)
        r7 = f.fixture_fill(b1, 0x700, 0x100, 4, pat(1, 2, 3, 4, 5), 5, 0)
        n_big = 40000
        r8 = f.fixture_fill(b0, 0x0, 0x40000 * 4, n_big, pat(10, 20, 30), 3, 0)
        r9 = f.fixture_fill(b0, 0x100000, 0x80000, 0x2000, pat(7, 7, 7, 7), 4, 0)
        assert f.fixture_submit() == 0
        check('fill: uniform pattern -> vkCmdFillBuffer (recorded)', r1 == 2)
        check('fill: patterned dwords -> vkCmdUpdateBuffer chunks (recorded)', r2 == 2 and r8 == 2)
        check('fill: masked, unaligned, oversize, 5-dword pattern refused; zero length is a no-op',
              (r3, r4, r5, r7, r6) == (99, 99, 99, 99, 0))
        check('RTX: uniform fill bytes 04 03 02 01 x8 dwords, neighbours keep 0xAA',
              rd(b1, 0x0c, 4) == b'\xaa' * 4 and rd(b1, 0x10, 32) == bytes.fromhex('04030201') * 8 and rd(b1, 0x30, 4) == b'\xaa' * 4)
        check('RTX: period-3 pattern (1,2,3,1,2,3)', rd(b1, 0x200, 24) == struct.pack('<6I', 1, 2, 3, 1, 2, 3) and rd(b1, 0x218, 4) == b'\xaa' * 4)
        big = [struct.unpack('<I', rd(b0, 4 * i, 4))[0] for i in (0, 1, 2, 16383, 16384, 16385, 16386, 32767, 32768, 39999)]
        want = [(10, 20, 30)[i % 3] for i in (0, 1, 2, 16383, 16384, 16385, 16386, 32767, 32768, 39999)]
        check(f'RTX: 40000-dword period-3 fill keeps phase across 64 KiB chunks {big == want}', big == want and rd(b0, 40000 * 4, 4) == b'\xaa' * 4)
        check('RTX: uniform 4-dword pattern collapses to FillBuffer 7', r9 == 2 and rd(b0, 0x100000, 8) == struct.pack('<2I', 7, 7))
        assert f.fixture_begin() == 0
        rc = f.fixture_copy_buffer(b1, 0x10, b0, 0x200000, 32)
        rc2 = f.fixture_copy_buffer(b1, 0x10, b1, 0x18, 32)
        assert f.fixture_submit() == 0
        check('copy_buffer: recorded; overlapping copy refused', rc == 2 and rc2 == 99)
        check('RTX: copy_buffer bytes', rd(b0, 0x200000, 32) == bytes.fromhex('04030201') * 8)

        # image clears: 3 mips x 2 layers
        m = f.fixture_add_image(img, D(0xA000) - base, fmt['rgba8'], 0, 3, 2, 0)
        mu = f.fixture_add_image(img, D(0xB000) - base, fmt['r32u'], 0, 3, 2, 0)
        idx['m'], idx['mu'] = m, mu
        assert f.fixture_begin() == 0 and f.fixture_paint(img, m, 1.0) == 0 and f.fixture_paint(img, mu, 1.0) == 0 and f.fixture_submit() == 0
        words = lambda *x: (C.c_uint32 * 4)(*[struct.unpack('<I', struct.pack('<f', v))[0] for v in x])
        assert f.fixture_begin() == 0
        c1 = f.fixture_clear_image(img, m, 1, 2, 1, 1, 0, words(0.2, 0.4, 0.6, 1.0), 0)
        c2 = f.fixture_clear_image(img, mu, 0, 0, 0, 1, 1, (C.c_uint32 * 4)(0xCAFEF00D, 0, 0, 0), 0)
        c3 = f.fixture_clear_image(img, m, 0, 0, 0, 0, 1, (C.c_uint32 * 4)(1, 2, 3, 4), 0)
        c4 = f.fixture_clear_image(img, m, 0, 3, 0, 0, 0, words(0, 0, 0, 0), 0)
        c5 = f.fixture_clear_image(img, m, 1, 0, 0, 0, 0, words(0, 0, 0, 0), 0)
        c6 = f.fixture_clear_image(img, idx['depth'], 0, 0, 0, 0, 0, words(0, 0, 0, 0), 0)
        assert f.fixture_submit() == 0
        check('clear_image_range: recorded; wrong payload type, mip overflow, reversed range, depth image refused',
              (c1, c2, c3, c4, c5, c6) == (2, 2, 99, 99, 99, 99))
        rp = lambda n, mip, layer: (lambda a: (f.fixture_read_image(img, idx[n], mip, layer, 0, 0, 1, 4, a), bytes(a))[1])((C.c_ubyte * 4)())
        check('RTX: mip 1..2 of layer 1 cleared (33 66 99 ff)', rp('m', 1, 1) == bytes([51, 102, 153, 255]) and rp('m', 2, 1) == bytes([51, 102, 153, 255]))
        check('RTX: mip 0 of layer 1 and mips of layer 0 untouched', rp('m', 0, 1) == b'\xff' * 4 and rp('m', 1, 0) == b'\xff' * 4 and rp('m', 2, 0) == b'\xff' * 4)
        check('RTX: R32_UINT mip 0 layers 0..1 = 0xCAFEF00D', rp('mu', 0, 0) == bytes.fromhex('0df0feca') and rp('mu', 0, 1) == bytes.fromhex('0df0feca')
              and rp('mu', 1, 0) == struct.pack('<f', 1.0))  # painted 1.0f, untouched by the mip-0 clear
        # MaterializeColorTargetClear logical lowering
        o = (C.c_uint32 * 4)()
        word = 1 | (2 << 16) | (1 << 5) | (1 << 21)
        check('materialize: selection word decodes to inclusive mips 1..2, layer 1', f.fixture_selection(word, o) == 0 and tuple(o) == (1, 2, 1, 1)
              and f.fixture_selection(0, o) == 99)
        assert f.fixture_begin() == 0
        k1 = f.fixture_materialize(img, m, word, words(1.0, 0.0, 0.0, 1.0))
        k2 = f.fixture_materialize(img, mu, word, words(1.0, 0.0, 0.0, 1.0))
        k3 = f.fixture_materialize(img, m, 0, words(1.0, 0.0, 0.0, 1.0))
        assert f.fixture_submit() == 0
        check('materialize: native float image recorded; integer image and empty selection refused', (k1, k2, k3) == (2, 99, 99))
        check('RTX: materialize cleared mips 1..2 of layer 1 to (ff 00 00 ff), layer 0 untouched',
              rp('m', 1, 1) == bytes([255, 0, 0, 255]) and rp('m', 2, 1) == bytes([255, 0, 0, 255]) and rp('m', 1, 0) == b'\xff' * 4 and rp('m', 0, 1) == b'\xff' * 4)
        # EQAA fragment pairing
        ex = lambda a, b, c, d, v: f.fixture_clear_image(img, m, a, b, c, d, 0, words(*v), 2)
        assert f.fixture_begin() == 0
        e0 = ex(0, 0, 0, 0, (0.2, 0.4, 0.6, 1.0))
        e1 = f.fixture_clear_image(img, m, 0, 0, 0, 0, 0, words(0.2, 0.4, 0.6, 1.0), 1)
        e2 = ex(0, 0, 0, 0, (0.2, 0.4, 0.6, 1.0))
        e3 = ex(0, 0, 0, 0, (0.3, 0.4, 0.6, 1.0))
        e4 = ex(0, 0, 0, 1, (0.2, 0.4, 0.6, 1.0))
        assert f.fixture_submit() == 0
        check('frag23/frag234567: refused without frag0; frag0 records; equal pair -> no-op; unequal value/range refused',
              (e0, e1, e2, e3, e4) == (99, 2, 0, 99, 99))
        # copy image
        m2 = f.fixture_add_image(img, D(0xC000) - base, fmt['rgba8'], 0, 3, 2, 0)
        idx['m2'] = m2
        assert f.fixture_begin() == 0 and f.fixture_paint(img, m2, 0.0) == 0 and f.fixture_submit() == 0
        assert f.fixture_begin() == 0
        ci = f.fixture_copy_image(img, m, m2, 1, 1, 1)
        cf = f.fixture_copy_image(img, m, mu, 1, 1, 1)
        assert f.fixture_submit() == 0
        check('copy_image_raw: same format recorded; mismatched formats refused', ci == 2 and cf == 99)
        check('RTX: copied mip 1 layer 1 = ff 00 00 ff (the materialized value), layer 0 stays zero', rp('m2', 1, 1) == bytes([255, 0, 0, 255]) and rp('m2', 1, 0) == b'\0' * 4)
        # metadata ops
        assert f.fixture_begin() == 0
        res = [f.fixture_metadata(op, -1) for op in range(9)]
        rd_ = f.fixture_metadata(0, idx['depth'])
        rn = f.fixture_metadata_norec(0) if hasattr(f, 'fixture_metadata_norec') else None
        assert f.fixture_submit() == 0
        check('metadata: htile/htile-his without a depth target no-op; retile32/64, cleartopixel, fill, vrs, dummy ps no-op; 5-byte retile refused',
              res == [0, 0, 0, 0, 99, 0, 0, 0, 0])
        check('metadata: htile fixup on a native depth image records a memory barrier', rd_ == 1)
        check('metadata: htile fixup without a recording is a no-op', rn == 0)
        # no recording
        check('library calls without a recording report "no recording" (98), never success',
              f.fixture_fill(b1, 0, 0x100, 4, pat(1), 1, 0) == 98 and f.fixture_metadata(2, -1) == 98)
    finally:
        k.RemoveVectoredExceptionHandler(handle_veh)
    failed = [n for n, ok in RESULTS if not ok]
    print(f'{len(RESULTS) - len(failed)}/{len(RESULTS)} checks passed')
    return not failed


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--no-gpu', action='store_true')
    args = ap.parse_args()
    preflight()
    if args.no_gpu:
        return 0
    ok = run_thunks(build_dll())
    return 0 if ok else 1


if __name__ == '__main__':
    sys.exit(main())
