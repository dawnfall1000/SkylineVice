"""Lowered draw/copy readers: byte preflight, emitted x64 entry thunks driving
the integrated startup_reader_draws.rs + startup_reader_chokes.rs on a real Vulkan device.

  py -3.12 tools/title-startup/tests/prim/test_ps5_reader_draws.py [--no-gpu]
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
import mmap
from pathlib import Path
import struct
import subprocess
import sys

import capstone
import numpy as np

import installers.prim.attach_ps5_reader_draws as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
DEPS = ROOT / 'target/arena-host/release/deps'
OUT = ROOT / 'target/wk-reader-draws'
SRC = ROOT / 'crates/skylinevice-arena-host/src'
STAGES = ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')
U64, I32, U32 = struct.Struct('<Q'), struct.Struct('<i'), struct.Struct('<I')
PE = lambda va: va + 0x10000
FUNCS = {0x0008DF30: 0x25ec, 0x0006E830: 0x309d, 0x0026A900: 0x1918}


def preflight():
    elf_path = ROOT / '_decomp/ps5-retail/eboot.elf'
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, raw in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2) == bytes.fromhex(raw), hex(va)
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        windows = [(va, va + len(raw) // 2) for va, raw in mod.WINDOWS]
        scanned = 0
        for start, size in FUNCS.items():
            starts = set()
            for ins in md.disasm(elf_bytes(elf, start, size), start):
                scanned += 1
                starts.add(ins.address)
                if ins.mnemonic.startswith('j') or ins.mnemonic == 'call':
                    try:
                        target = int(ins.op_str, 16)
                    except ValueError:
                        continue
                    for lo, hi in windows:
                        assert not (lo < target < hi), f'{ins.address:#x} branches into window {lo:#x}'
            assert start + 8 in starts, f'{start:#x}+8 is not an instruction boundary'
        # Whole executable segment: no E8/E9 rel32 lands strictly inside a prologue window.
        text_va, text_size = 0x0, 0x8F692DC
        raw = np.frombuffer(elf[0x4000:0x4000 + text_size], dtype=np.uint8)
        idx = np.nonzero((raw[:-5] == 0xE8) | (raw[:-5] == 0xE9))[0]
        rel = (raw[idx + 1].astype(np.int64) | (raw[idx + 2].astype(np.int64) << 8)
               | (raw[idx + 3].astype(np.int64) << 16) | (raw[idx + 4].astype(np.int64) << 24))
        rel = np.where(rel >= 1 << 31, rel - (1 << 32), rel)
        targets = idx + text_va + 5 + rel
        hits = sum(int(np.count_nonzero((targets > lo) & (targets < hi))) for lo, hi in windows)
        entry_calls = {lo: int(np.count_nonzero((targets == lo) & (raw[idx] == 0xE8))) for lo, _ in windows}
    assert hits == 0, f'{hits} rel32 branches land inside a prologue window'
    print(f'ELF: {len(mod.WINDOWS)} windows + {len(mod.ANCHORS)} anchors match; {scanned} instructions in the '
          f'3 bodies; byte-level rel32 scan of the text segment: 0 targets inside windows; '
          f'direct E8 callers {{{", ".join(f"{k:08X}: {v}" for k, v in entry_calls.items())}}}', flush=True)
    for stage in STAGES:
        path = ROOT / 'target' / stage / 'retail.exe'
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            scene, patches = bytearray(), []
            iat = lambda name: 0x30000000 + 8 * list(mod.EXPORTS).index(name)
            n = mod.install_reader_draws(scene, 0x20000000, iat, lambda *p: patches.append(p), read)
            assert n == len(mod.WINDOWS) == 5, n
            for wrong, raw in mod.WINDOWS + mod.ANCHORS:
                def corrupt(r, k, wrong=wrong):
                    data = bytearray(read(r, k))
                    if r <= PE(wrong) < r + k:
                        data[PE(wrong) - r] ^= 0xff
                    return bytes(data)
                rec, frag = [], bytearray()
                try:
                    mod.install_reader_draws(frag, 0x20000000, iat, lambda *p: rec.append(p), corrupt)
                except ValueError:
                    assert not rec and not frag
                else:
                    raise AssertionError(f'corrupt byte at {wrong:#x} admitted')
        print(f'{stage}: 5 windows + {len(mod.ANCHORS)} anchors match, {len(scene)} thunk bytes, '
              f'every corrupted window/anchor refused', flush=True)


def build_dll():
    OUT.mkdir(parents=True, exist_ok=True)
    cmd = ['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
           '--cfg', 'reader_chokes_fixture', '--crate-name', 'reader_draws_fixture',
           str(ROOT / 'crates/skylinevice-arena-host/tests/startup_reader_draws_fixture.rs'),
           '--extern', f'ash={DEPS / "libash-1a73d902eb6b27d5.rlib"}',
           '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}',
           '-L', f'dependency={DEPS}', '--out-dir', str(OUT)]
    subprocess.run(cmd, check=True)
    return OUT / 'reader_draws_fixture.dll'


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
    base = k.VirtualAlloc(None, 0x10000000, 0x2000, 0x40)  # reserve 256 MiB
    assert base

    def commit(rva, size):
        assert k.VirtualAlloc(base + (rva & ~0xfff), ((rva & 0xfff) + size + 0xfff) & ~0xfff, 0x1000, 0x40)

    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))

    SCENE, IAT, DATA, CODE, LAND = 0x09A00000, 0x09B00000, 0x09C00000, 0x09D00000, 0x09E00000
    commit(SCENE, 0x10000); commit(IAT, 0x1000); commit(DATA, 0x100000); commit(CODE, 0x10000)
    commit(LAND, 0x1000)
    QUAD_CELL = PE(0x0E3CF370)
    commit(QUAD_CELL, 8)
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw in mod.WINDOWS + mod.ANCHORS:
        commit(PE(va) - 16, 96)
        put(PE(va), elf_bytes(elf, va, len(raw) // 2))
    handle = C.c_void_p(dll._handle)
    iat_slots = {}
    for i, name in enumerate(mod.EXPORTS):
        addr = k.GetProcAddress(handle, name)
        assert addr, name
        put(IAT + 8 * i, U64.pack(addr))
        iat_slots[name] = IAT + 8 * i
    scene = bytearray()

    def retarget(site, original, target, opcode):
        exp = bytes.fromhex(original)
        assert C.string_at(base + site, len(exp)) == exp, hex(site)
        put(site, (opcode + I32.pack(target - site - 5)).ljust(len(exp), b'\x90'))

    read = lambda r, n: C.string_at(base + r, n)
    assert mod.install_reader_draws(scene, SCENE, lambda n: iat_slots[n], retarget, read) == 5
    put(SCENE, scene)

    CELLS = DATA + 0xF0000

    def rip_store(code, at, prefix, cell):
        end = at + len(code) + len(prefix) + 4
        code += prefix + I32.pack(cell - end)

    # Stock body after the replayed prologue: record rdi rsi rdx rcx and the
    # count, undo the 3 pushes, return a per-entry magic.
    for i, op in enumerate(mod.ENTRIES):
        at = PE(op) + 8
        code = bytearray()
        for prefix, off in (('48893d', 0), ('488935', 8), ('488915', 16), ('48890d', 24)):
            rip_store(code, at, bytes.fromhex(prefix), CELLS + 0x40 * i + off)
        rip_store(code, at, bytes.fromhex('48ff05'), CELLS + 0x40 * i + 32)
        code += bytes.fromhex('415e415f5d') + b'\xb8' + U32.pack(0x5350 + i) + b'\xc3'
        put(at, code)
    put(LAND, bytes.fromhex('b8adde0000c3'))

    traps = []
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
        rip.value = base + LAND
        return -1

    def call(entry_rva, regs):
        code = bytearray.fromhex('535556574154415541564157' + '4881ec58010000' + '488dac2450010000')
        ops = {'rax': '48b8', 'rcx': '48b9', 'rdx': '48ba', 'rbx': '48bb', 'rsi': '48be', 'rdi': '48bf'}
        regs = {'rax': 0x1111, **regs}
        for reg, value in regs.items():
            code += bytes.fromhex(ops[reg]) + U64.pack(value)
        at = CODE + len(code)
        code += b'\xe8' + I32.pack(entry_rva - (at + 5))
        code += bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3')
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint64)(base + CODE)()

    img = base
    D = lambda off: base + DATA + off
    dq = lambda addr: C.c_uint64.from_address(addr).value
    db = lambda addr: C.c_uint8.from_address(addr).value

    def putp(addr, data):
        put(addr - base, data)

    # ---- engine objects
    EFFECT, TECH, OBJECTS = D(0x1000), D(0x1400), D(0x1800)
    PASS, TABLE, PASS2 = D(0x2000), D(0x2100), D(0x2200)
    UBO = D(0x3000)
    TARGET, SAMPLED_S, SAMPLED_U, SAMPLED_T, VB, IB, QUADS = (D(0x4000 + 0x100 * i) for i in range(7))
    STOCK_VIEW, STOCK_RT, NULL_VIEW, DESC = D(0x5000), D(0x5100), D(0x5200), D(0x5300)
    OBJ_S0, OBJ_S, OBJ_T, OBJ_STOCK = D(0x6000), D(0x6100), D(0x6200), D(0x6300)
    DSTR, SRCR = D(0x7000), D(0x7100)
    CTX = D(0x10000)
    putp(DESC, bytes(range(0x40, 0x60)))
    for rec in (STOCK_VIEW,):
        putp(rec + 0x18, U64.pack(DESC))
    putp(STOCK_RT + 0x20, b'\x22' * 0x80)
    # Effect: technique 1, base pass 3 -> objects[3] = PASS.
    putp(EFFECT + 0xCF8, struct.pack('<H', 2))
    putp(EFFECT + 0xC68, U64.pack(TECH))
    putp(EFFECT + 0xC78, U64.pack(OBJECTS))
    putp(TECH, U32.pack(0) + U32.pack(3 << 15))
    putp(OBJECTS + 8 * 3, U64.pack(PASS))
    # Pass: stage 0 only; table A1 B1 C1 entries (slot | dword << 16).
    for p in (PASS, PASS2):
        putp(p + 0x50, bytes([0, 0xFF, 0xFF, 0xFF]))
        putp(p + 0x30, U64.pack(TABLE))
    putp(TABLE + 0x0A, bytes([1, 1, 1, 0, 0, 0]))
    putp(TABLE + 0x18, U32.pack(3 | 4 << 16) + U32.pack(5 | 8 << 16) + U32.pack(7 | 16 << 16))
    packed = lambda stage, slot, dword: (stage << 32) | (slot << 16) | dword
    dll.fixture_set_pass.argtypes = [C.c_size_t] * 3 + [C.c_uint64] * 3
    dll.fixture_set_pass(EFFECT, 1, 0, packed(0, 3, 4), packed(0, 5, 8), packed(0, 7, 16))

    def set_ctx(target=None, a=None, a_len=0, b=None, c=None, index=None, pass_=PASS, prim=4,
                modifier=0x20000000, shift=1, dirty=0, callback=0, deferred=0):
        putp(CTX, b'\0' * 0x4A000)
        putp(CTX + 0x40 + 8 * 3, U64.pack(a or 0))
        putp(CTX + 0x6200 + 2 * 3, struct.pack('<H', a_len))
        putp(CTX + 0x40 + 8 * 5, U64.pack(b or 0))
        putp(CTX + 0x39C0 + 8 * 7, U64.pack(c or 0))
        putp(CTX + 0x121D8, U64.pack(pass_))
        putp(CTX + 0x125D8, U64.pack(D(0x9000)))
        putp(CTX + 0x1222D, bytes([prim]))
        putp(CTX + 0x124C8, U64.pack(index or 0))
        putp(CTX + 0x49064, bytes([shift]))
        putp(CTX + 0x49068, U64.pack(modifier))
        putp(CTX + 0x124D0, U64.pack(target or 0))
        putp(CTX + 0x1251C, U32.pack(1 if target else 0))
        putp(CTX + 0x20, U64.pack(dirty))
        putp(CTX + 0x121A0, U64.pack(callback))
        putp(CTX + 0x1E690, U32.pack(deferred))

    results = []

    def check(name, cond):
        results.append((name, bool(cond)))
        print(('ok   ' if cond else 'FAIL ') + name, flush=True)

    handle_veh = k.AddVectoredExceptionHandler(1, veh)
    try:
        name = C.create_string_buffer(64)
        assert dll.fixture_setup(name, 64) == 0
        print(f'Vulkan device: {name.value.decode()}', flush=True)
        dll.fixture_add_native.restype = C.c_int64
        dll.fixture_add_native.argtypes = [C.c_size_t, C.c_size_t, C.c_uint32, C.c_size_t, C.c_char_p, C.c_size_t]
        dll.fixture_new_image.restype = C.c_int64
        dll.fixture_paint.argtypes = [C.c_size_t, C.c_size_t] + [C.c_float] * 4
        dll.fixture_read_texel.argtypes = [C.c_size_t, C.c_uint32, C.c_int32, C.c_int32, C.POINTER(C.c_float)]

        def add(rec, kind, aux=0, data=b''):
            r = dll.fixture_add_native(img, rec, kind, aux, data, len(data))
            assert r >= 0, (hex(rec), kind)
            return r

        def texel(index, layout, x, y):
            out = (C.c_float * 4)()
            assert dll.fixture_read_texel(index, layout, x, y, out) == 0
            return [round(v, 6) for v in out]

        def cells(i):
            return [dq(base + CELLS + 0x40 * i + o) for o in (0, 8, 16, 24, 32)]

        f2 = lambda *v: struct.pack('<%df' % len(v), *v)
        t = add(TARGET, 0)                               # colour target, creation clear
        s0 = dll.fixture_new_image(); s = dll.fixture_new_image(); u = dll.fixture_new_image()
        add(SAMPLED_S, 2, s); add(SAMPLED_U, 2, u); add(SAMPLED_T, 2, t)
        verts = f2(-1, -1, 0, -1, -1, 1, 0, 1,   0, -1, 1, -1, 0, 1, 1, 1)
        add(VB, 3, 0, verts)
        add(IB, 3, 0, struct.pack('<6H', 0, 1, 2, 2, 1, 3))
        add(OBJ_S0, 4, s0); add(OBJ_S, 5, s); add(OBJ_T, 4, t)
        assert dll.fixture_paint(img, s0, 0.5, 0.25, 1.0, 1.0) == 0

        def region(addr, obj, box=(0, 0, 0, 0, 0, 0), sub=0xFFFFFFFF, kind=0):
            putp(addr, U32.pack(kind) + b'\0' * 4 + U64.pack(obj) + b'\0' * 16 + struct.pack('<6I', *box)
                 + U32.pack(sub))

        # ---- COPY
        set_ctx()
        region(DSTR, OBJ_STOCK); region(SRCR, OBJ_STOCK)
        n0 = cells(2)[4]
        traps.clear()
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY stock: prologue replayed, stock body gets exact (ctx, dst, src)',
              not traps and r == 0x5352 and cells(2)[:3] == [CTX, DSTR, SRCR] and cells(2)[4] == n0 + 1)
        region(DSTR, OBJ_S); region(SRCR, OBJ_STOCK)
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY mixed native/stock texture -> focused UD2', r == 0xdead and len(traps) == 1)
        traps.clear()
        region(DSTR, OBJ_S); region(SRCR, OBJ_S0)
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY native without an active recording -> focused UD2', r == 0xdead and len(traps) == 1)
        assert dll.fixture_begin() == 0
        traps.clear()
        set_ctx(deferred=2)
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY native with pending deferred ops (0026A945) -> focused UD2', r == 0xdead and len(traps) == 1)
        traps.clear()
        set_ctx()
        region(SRCR, OBJ_S0, kind=1)
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY CPU source into a native texture -> focused UD2', r == 0xdead and len(traps) == 1)
        traps.clear()
        region(SRCR, OBJ_S0)
        n0 = cells(2)[4]
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY native whole-resource: returns to caller, stock body skipped, ctx+12124 set',
              not traps and r == 0x1111 and cells(2)[4] == n0 and db(CTX + 0x12124) == 1)
        assert dll.fixture_submit() == 0
        v = texel(s, 2, 5, 7)
        check(f'RTX: native copy S0 -> S texel {v}', v == [0.5, 0.25, 1.0, 1.0])

        # ---- DRAW-INDEXED
        putp(UBO, f2(1.0, 0.5, 0.25, 1.0))
        set_ctx(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, index=IB)
        n0 = cells(0)[4]
        traps.clear()
        r = call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': 6, 'rdx': 0, 'rcx': 0})
        check('DRAW-INDEXED native without an active recording -> focused UD2', r == 0xdead and len(traps) == 1)
        assert dll.fixture_begin() == 0
        traps.clear()
        up0 = dll.fixture_uploads()
        r = call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': 6, 'rdx': 0, 'rcx': 0})
        check('DRAW-INDEXED native: recorded, returns to caller, stock body skipped, ctx+12124 set',
              not traps and r == 0x1111 and cells(0)[4] == n0 and db(CTX + 0x12124) == 1)
        check('DRAW-INDEXED pending A constants uploaded once (16 bytes)', dll.fixture_uploads() == up0 + 1)
        check('DRAW-INDEXED dirty bits left pending for the console stream',
              dq(CTX + 0x20) == 0 and dq(CTX + 0x123B0) == 0 and struct.unpack('<H', C.string_at(CTX + 0x6200 + 6, 2))[0] == 16)
        assert dll.fixture_submit() == 0
        left, right = texel(t, 0, 0, 0), texel(t, 0, 63, 31)
        check(f'RTX: indexed draw left half = sampled S * constants {left}', left == [0.5, 0.125, 0.25, 1.0])
        check(f'RTX: right half keeps the creation clear {right}', right == [0.25, 0.5, 0.75, 1.0])

        # ---- DRAW-AUTO: strip of vertices 4..7 (right half), first_vertex from EDX
        putp(UBO, f2(0.5, 1.0, 1.0, 1.0))
        set_ctx(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, prim=5)
        assert dll.fixture_begin() == 0
        traps.clear()
        n0 = cells(1)[4]
        r = call(PE(mod.OP_DRAW_AUTO), {'rdi': CTX, 'rsi': 4, 'rdx': 4})
        check('DRAW-AUTO native strip: recorded, returns to caller', not traps and r == 0x1111 and cells(1)[4] == n0)
        assert dll.fixture_submit() == 0
        left, right = texel(t, 0, 0, 0), texel(t, 0, 63, 31)
        check(f'RTX: auto draw right half {right}, left kept {left}',
              right == [0.25, 0.25, 1.0, 1.0] and left == [0.5, 0.125, 0.25, 1.0])

        # ---- modifier gate (0008E098): no draw packet -> no native draw
        putp(UBO, f2(0.0, 0.0, 0.0, 0.0))
        set_ctx(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, index=IB, modifier=0)
        assert dll.fixture_begin() == 0
        traps.clear()
        r = call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': 6, 'rdx': 0, 'rcx': 0})
        check('DRAW-INDEXED with ctx+49068 & E0000000 == 0: native, nothing recorded, ctx+12124 set',
              not traps and r == 0x1111 and db(CTX + 0x12124) == 1)
        assert dll.fixture_submit() == 0
        check('RTX: gated draw left pixels unchanged', texel(t, 0, 0, 0) == [0.5, 0.125, 0.25, 1.0])

        # ---- stock draws replay
        set_ctx(target=STOCK_RT, a=STOCK_VIEW, b=STOCK_VIEW, c=STOCK_VIEW, index=STOCK_VIEW)
        n0 = cells(0)[4]
        traps.clear()
        r = call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': 6, 'rdx': 7, 'rcx': 9})
        check('DRAW-INDEXED all stock: prologue replayed, exact (ctx, count, first, offset)',
              not traps and r == 0x5350 and cells(0) == [CTX, 6, 7, 9, n0 + 1])
        n0 = cells(1)[4]
        r = call(PE(mod.OP_DRAW_AUTO), {'rdi': CTX, 'rsi': 3, 'rdx': 2})
        check('DRAW-AUTO all stock: prologue replayed, exact (ctx, count, first)',
              not traps and r == 0x5351 and cells(1)[:3] == [CTX, 3, 2] and cells(1)[4] == n0 + 1)
        set_ctx(target=STOCK_RT, a=STOCK_VIEW, b=NULL_VIEW, c=STOCK_VIEW, index=STOCK_VIEW)
        r = call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': 6, 'rdx': 0, 'rcx': 0})
        check('DRAW-INDEXED stock with a null +18 view: left to the stock read guard',
              not traps and r == 0x5350)

        # ---- focused stops
        assert dll.fixture_begin() == 0
        stops = (
            ('native target + stock sampled view', dict(target=TARGET, a=UBO, a_len=16, b=STOCK_VIEW, c=VB, index=IB)),
            ('native target + null +18 view', dict(target=TARGET, a=UBO, a_len=16, b=NULL_VIEW, c=VB, index=IB)),
            ('native target + stock index object', dict(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, index=STOCK_VIEW)),
            ('native view on a stock target', dict(target=STOCK_RT, a=UBO, a_len=16, b=SAMPLED_S, c=VB, index=STOCK_VIEW)),
            ('pass without a lowered pipeline', dict(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, index=IB, pass_=PASS2)),
            ('pending ctx+121A0 draw callback', dict(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, index=IB,
                                                     dirty=0x10000000000, callback=D(0x9100))),
            ('sampled image no tracked producer wrote', dict(target=TARGET, a=UBO, a_len=16, b=SAMPLED_U, c=VB, index=IB)),
            ('target sampled by its own draw', dict(target=TARGET, a=UBO, a_len=16, b=SAMPLED_T, c=VB, index=IB)),
            ('unsupported index size shift 3', dict(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, index=IB, shift=3)),
        )
        for what, kw in stops:
            set_ctx(**kw)
            traps.clear()
            r = call(PE(mod.OP_DRAW_INDEXED), {'rdi': CTX, 'rsi': 6, 'rdx': 0, 'rcx': 0})
            check(f'DRAW-INDEXED {what} -> focused UD2', r == 0xdead and len(traps) == 1)
        set_ctx(target=TARGET, a=UBO, a_len=16, b=SAMPLED_S, c=VB, prim=0x13)
        putp(base + QUAD_CELL, U64.pack(STOCK_VIEW))
        traps.clear()
        r = call(PE(mod.OP_DRAW_AUTO), {'rdi': CTX, 'rsi': 4, 'rdx': 0})
        check('DRAW-AUTO quads with the stock global quad index object -> focused UD2',
              r == 0xdead and len(traps) == 1)
        assert dll.fixture_submit() == 0

        # ---- partial copy into the tracked target (box + subresource 0)
        set_ctx()
        region(DSTR, OBJ_T, box=(60, 0, 0, 64, 4, 0), sub=0)
        region(SRCR, OBJ_S0, box=(0, 0, 0, 4, 4, 0), sub=0)
        assert dll.fixture_begin() == 0
        traps.clear()
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY native box (0,0)-(4,4) -> (60,0) mip 0 slice 0', not traps and r == 0x1111)
        assert dll.fixture_submit() == 0
        a, b, c = texel(t, 2, 63, 0), texel(t, 2, 59, 0), texel(t, 2, 0, 0)
        check(f'RTX: copied box {a}, outside box kept {b} / {c}',
              a == [0.5, 0.25, 1.0, 1.0] and b == [0.25, 0.25, 1.0, 1.0] and c == [0.5, 0.125, 0.25, 1.0])
        region(DSTR, OBJ_T, box=(60, 0, 0, 64, 4, 0), sub=0)
        region(SRCR, OBJ_S0, box=(0, 0, 0, 8, 4, 0), sub=0)
        assert dll.fixture_begin() == 0
        traps.clear()
        r = call(PE(mod.OP_COPY), {'rdi': CTX, 'rsi': DSTR, 'rdx': SRCR})
        check('COPY scaled box -> focused UD2', r == 0xdead and len(traps) == 1)
        assert dll.fixture_submit() == 0
        check('every recording lease retired after its fence', dll.fixture_retained() == 0)
    finally:
        k.RemoveVectoredExceptionHandler(handle_veh)
    failed = [n for n, ok in results if not ok]
    print(f'{len(results) - len(failed)}/{len(results)} thunk/device checks passed')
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
