"""Reader choke points: byte preflight, CFG interior check, emitted x64 thunks
driving the real startup_reader_chokes.rs (fixture owner table) on a real
Vulkan device.

  py -3.12 tools/title-startup/tests/prim/test_ps5_reader_chokes.py [--no-gpu]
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

import installers.prim.attach_ps5_reader_chokes as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
DEPS = ROOT / 'target/arena-host/release/deps'
OUT = ROOT / 'target/wk-reader-chokes'
STAGES = ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')
U64, I32 = struct.Struct('<Q'), struct.Struct('<i')
PE = lambda va: va + 0x10000
# Enclosing functions (ELF VA, size) from the IDA function table (f68-ida-pseudo.txt headers).
FUNCS = {
    0x0006E830: 0x309d, 0x0008DF30: 0x25ec, 0x00129BB0: 0x1980,
    0x0026A900: 0x1918, 0x01989580: 0x3442, 0x000227E0: 0x2d222,
}


def owner(va):
    return next(f for f, n in FUNCS.items() if f <= va < f + n)


def preflight():
    elf_path = ROOT / '_decomp/ps5-retail/eboot.elf'
    with elf_path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, raw in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2) == bytes.fromhex(raw), hex(va)
        # No direct branch/call may land strictly inside a patch window.
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        windows = [(va, va + len(raw) // 2) for va, raw in mod.WINDOWS]
        scanned = 0
        for start, size in FUNCS.items():
            code = elf_bytes(elf, start, size)
            for ins in md.disasm(code, start):
                scanned += 1
                if ins.mnemonic.startswith('j') or ins.mnemonic == 'call':
                    try:
                        target = int(ins.op_str, 16)
                    except ValueError:
                        continue
                    for lo, hi in windows:
                        assert not (lo < target < hi), f'{ins.address:#x} branches into window {lo:#x}'
            # Linear disassembly must hit every window start in this function.
        for lo, hi in windows:
            f = owner(lo)
            starts = {i.address for i in md.disasm(elf_bytes(elf, f, FUNCS[f]), f)}
            assert lo in starts and hi in starts, f'window {lo:#x}..{hi:#x} not on instruction boundaries'
    print(f'ELF: {len(mod.WINDOWS)} windows + {len(mod.ANCHORS)} anchors match; '
          f'{scanned} instructions scanned, no branch into a window interior', flush=True)
    for stage in STAGES:
        path = ROOT / 'target' / stage / 'retail.exe'
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            scene, patches = bytearray(), []
            iat = lambda name: 0x30000000 + 8 * list(mod.EXPORTS).index(name)
            n = mod.install_reader_chokes(scene, 0x20000000, iat, lambda *p: patches.append(p), read)
            assert n == len(mod.WINDOWS) == 15, n
            for wrong, raw in mod.WINDOWS + mod.ANCHORS:
                def corrupt(r, k, wrong=wrong):
                    data = bytearray(read(r, k))
                    if r <= PE(wrong) < r + k:
                        data[PE(wrong) - r] ^= 0xff
                    return bytes(data)
                rec, frag = [], bytearray()
                try:
                    mod.install_reader_chokes(frag, 0x20000000, iat, lambda *p: rec.append(p), corrupt)
                except ValueError:
                    assert not rec and not frag
                else:
                    raise AssertionError(f'corrupt byte at {wrong:#x} admitted')
        print(f'{stage}: 15 windows match, {len(scene)} thunk bytes, every corrupted window/anchor refused',
              flush=True)


def build_dll():
    OUT.mkdir(parents=True, exist_ok=True)
    cmd = ['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
           '--cfg', 'reader_chokes_fixture', '--crate-name', 'reader_chokes_fixture',
           str(ROOT / 'crates/skylinevice-arena-host/tests/startup_reader_chokes_fixture.rs'),
           '--extern', f'ash={DEPS / "libash-1a73d902eb6b27d5.rlib"}',
           '--extern', f'anyhow={DEPS / "libanyhow-f75d33db06c286de.rlib"}',
           '-L', f'dependency={DEPS}', '--out-dir', str(OUT)]
    subprocess.run(cmd, check=True)
    return OUT / 'reader_chokes_fixture.dll'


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
    base = k.VirtualAlloc(None, 0x0A000000, 0x2000, 0x40)  # reserve
    assert base

    def commit(rva, size):
        assert k.VirtualAlloc(base + (rva & ~0xfff), ((rva & 0xfff) + size + 0xfff) & ~0xfff, 0x1000, 0x40)

    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))

    def q(rva):
        return C.c_uint64.from_address(base + rva).value

    SCENE, IAT, DATA, CODE, LAND = 0x09A00000, 0x09B00000, 0x09C00000, 0x09D00000, 0x09E00000
    commit(SCENE, 0x10000); commit(IAT, 0x1000); commit(DATA, 0x40000); commit(CODE, 0x10000)
    commit(LAND, 0x1000)
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw in mod.WINDOWS + mod.ANCHORS:
        commit(PE(va) - 16, 64)
        put(PE(va), elf_bytes(elf, va, len(raw) // 2))
    for va in (mod.SET_CX_INDIRECT, mod.MATERIALIZE_FN):
        commit(PE(va), 0x100)
    # IAT -> real sysv64 exports of the fixture DLL.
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
    assert mod.install_reader_chokes(scene, SCENE, lambda n: iat_slots[n], retarget, read) == 15
    put(SCENE, scene)

    # ---- stubs
    CELLS = DATA + 0x30000

    def rip_store(code, at, prefix, cell):
        # emit `prefix disp32` storing to CELLS cell; `at` = rva of this instruction
        end = at + len(code) + len(prefix) + 4
        code += prefix + I32.pack(cell - end)

    def stub(rva, stores, tail=b'\xc3', count_cell=None):
        code = bytearray()
        for prefix, cell in stores:
            rip_store(code, rva, bytes.fromhex(prefix), cell)
        if count_cell is not None:
            rip_store(code, rva, bytes.fromhex('48ff05'), count_cell)
        code += tail
        put(rva, code)

    # SetCxRegistersIndirect: rdi, rsi, rdx, count
    stub(PE(mod.SET_CX_INDIRECT), [('48893d', CELLS), ('488935', CELLS + 8), ('488915', CELLS + 16)],
         count_cell=CELLS + 24)
    # Materialize: rdi rsi rdx rcx r8 r9 [rsp+8], count
    mat = bytearray()
    m = PE(mod.MATERIALIZE_FN)
    for prefix, cell in (('48893d', 0x40), ('488935', 0x48), ('488915', 0x50), ('48890d', 0x58),
                         ('4c8905', 0x60), ('4c890d', 0x68)):
        rip_store(mat, m, bytes.fromhex(prefix), CELLS + cell)
    mat += bytes.fromhex('488b442408')
    rip_store(mat, m, bytes.fromhex('488905'), CELLS + 0x70)
    rip_store(mat, m, bytes.fromhex('48ff05'), CELLS + 0x78)
    mat += b'\xc3'
    put(m, mat)
    # SELECT stock body after the 8-byte prologue: record rdi, rsi, rdx, count; pop r14 r15 rbp; ret
    stub(PE(mod.SELECT) + 8, [('48893d', CELLS + 0x80), ('488935', CELLS + 0x88), ('488915', CELLS + 0x90)],
         tail=bytes.fromhex('415e415f5dc3'), count_cell=CELLS + 0x98)
    put(PE(mod.RT_COLOR_RESUME), b'\xc3')
    put(PE(mod.RT_DEPTH_RESUME), b'\xc3')
    for site, _ in mod.CLEAR_CALLS:
        put(PE(site) - 6, bytes.fromhex('4883ec084152'))  # sub rsp,8; push r10
        put(PE(site) + 5, bytes.fromhex('4883c410c3'))
    for site, raw, _ in mod.READS:
        put(PE(site) + 8, bytes.fromhex('c5fe7f01c5f877c3'))  # vmovdqu [rcx],ymm0; vzeroupper; ret
    put(LAND, bytes.fromhex('b8adde0000c3'))              # trap landing for call-entered sites
    put(LAND + 0x10, bytes.fromhex('4883c410b8adde0000c3'))  # landing for prefix-entered clears

    traps = []
    landing = [LAND]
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

    def call(entry_rva, regs, rbp_dcb=None):
        code = bytearray.fromhex('535556574154415541564157' + '4881ec58010000' + '488dac2450010000')
        if rbp_dcb is not None:
            code += bytes.fromhex('48b8') + U64.pack(rbp_dcb) + bytes.fromhex('4889442410')
        ops = {'rax': '48b8', 'rcx': '48b9', 'rdx': '48ba', 'rbx': '48bb', 'rsi': '48be', 'rdi': '48bf',
               'r8': '49b8', 'r9': '49b9', 'r10': '49ba', 'r14': '49be', 'r15': '49bf'}
        for reg, value in regs.items():
            code += bytes.fromhex(ops[reg]) + U64.pack(value)
        at = CODE + len(code)
        code += b'\xe8' + I32.pack(entry_rva - (at + 5))
        code += bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3')
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint64)(base + CODE)()

    img = base
    D = lambda off: base + DATA + off
    # records
    STOCK_VIEW, NATIVE_BUF, NULL_VIEW, TOKEN_VIEW = D(0x1000), D(0x2000), D(0x3000), D(0x4000)
    COLOR_A, COLOR_B, DEPTH_D, STOCK_RT, SAMPLED = D(0x5000), D(0x6000), D(0x7000), D(0x8000), D(0x9000)
    DESC, TOKEN, REGS = D(0xA000), D(0xB000), D(0xC000)
    CTX = DATA + 0x10000
    pattern = bytes(range(0x40, 0x60))
    put(DESC - base, pattern)
    put(TOKEN - base, struct.pack('<I', 0x31465854))
    put(REGS - base, b'\x11' * 0x100)
    for rec in (STOCK_VIEW, NATIVE_BUF):
        put(rec - base + 0x18, U64.pack(DESC))
    put(TOKEN_VIEW - base + 0x18, U64.pack(TOKEN))
    put(STOCK_RT - base + 0x20, b'\x22' * 0x80)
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
        dll.fixture_add_native.argtypes = [C.c_size_t, C.c_size_t, C.c_uint32, C.c_size_t]
        dll.fixture_read_texel.argtypes = [C.c_size_t, C.POINTER(C.c_float)]
        dll.fixture_read_depth.argtypes = [C.c_size_t, C.POINTER(C.c_float)]
        dll.fixture_paint.argtypes = [C.c_size_t, C.c_float]
        dll.fixture_render_scope.argtypes = [C.c_size_t, C.c_size_t, C.POINTER(C.c_uint32)]
        dll.fixture_probe.argtypes = [C.c_size_t, C.c_size_t]
        dll.fixture_unlowered.argtypes = [C.c_size_t]
        a = dll.fixture_add_native(img, COLOR_A, 0, 0)
        d = dll.fixture_add_native(img, DEPTH_D, 1, 0)
        b = dll.fixture_add_native(img, COLOR_B, 2, 0)
        dll.fixture_add_native(img, NATIVE_BUF, 3, 0)
        dll.fixture_add_native(img, SAMPLED, 4, a)
        assert min(a, d, b) >= 0
        check('resolve_binding: native storage range offset/range/shader offset', dll.fixture_probe(img, NATIVE_BUF) == 1)

        # ---- READ guards
        for site, raw, spill in mod.READS:
            reg = 'rax' if spill == 0x40 else 'rdx'
            n = 16 if raw[10:12] == 'fa' else 32
            out = D(0xD000)
            put(out - base, b'\0' * 32)
            traps.clear(); landing[0] = LAND
            r = call(PE(site), {reg: STOCK_VIEW, 'rcx': out})
            check(f'READ {site:08X} stock replays {n}-byte copy',
                  not traps and C.string_at(out, n) == pattern[:n])
            for view, what in ((NATIVE_BUF, 'native'), (NULL_VIEW, 'null +18'), (TOKEN_VIEW, 'orphan TXF1')):
                traps.clear()
                r = call(PE(site), {reg: view, 'rcx': out})
                check(f'READ {site:08X} {what} -> focused UD2', r == 0xdead and len(traps) == 1)
        check('READ unlowered bindings recorded (3 per site)', dll.fixture_unlowered(img) == 30)

        # ---- RT-EMIT
        cells = lambda *offs: [C.c_uint64.from_address(base + CELLS + o).value for o in offs]
        DCB = D(0xE000)
        before = cells(24)[0]
        traps.clear()
        call(PE(mod.RT_COLOR), {'r14': STOCK_RT, 'r15': 0xA0, 'rbx': 1, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT colour stock packs exact (dcb, view+20+80*slot, 0x10)',
              not traps and cells(0, 8, 16, 24) == [DCB, STOCK_RT + 0xA0, 0x10, before + 1])
        call(PE(mod.RT_COLOR), {'r14': COLOR_A, 'r15': 0x20, 'rbx': 0, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT colour native skips the CX pack', not traps and cells(24)[0] == before + 1)
        call(PE(mod.RT_DEPTH), {'rbx': DEPTH_D, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT depth native skips the CX pack', not traps and cells(24)[0] == before + 1)
        call(PE(mod.RT_DEPTH), {'rbx': STOCK_RT, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT depth stock packs exact (dcb, view+20, 0x11)',
              not traps and cells(0, 8, 16, 24) == [DCB, STOCK_RT + 0x20, 0x11, before + 2])
        r = call(PE(mod.RT_COLOR), {'r14': DEPTH_D, 'r15': 0x20, 'rbx': 0, 'r9': base + CTX}, rbp_dcb=DCB)
        check('RT depth record in colour slot -> focused UD2', r == 0xdead and len(traps) == 1)

        # ---- SELECT
        ctx = base + CTX
        put(CTX + 0x124D0, U64.pack(COLOR_A) + U64.pack(STOCK_RT))
        put(CTX + 0x12510, U64.pack(DEPTH_D))
        put(CTX + 0x1251C, struct.pack('<I', 2))
        traps.clear()
        r = call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 3, 'rdx': 1})
        check('SELECT native without an active recording -> focused UD2', r == 0xdead and len(traps) == 1)
        sel_count = cells(0x98)[0]
        assert dll.fixture_begin() == 0
        traps.clear()
        call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 3, 'rdx': 1})
        check('SELECT continues the stock body with exact (ctx, mask, flag)',
              not traps and cells(0x80, 0x88, 0x90, 0x98) == [ctx, 3, 1, sel_count + 1])
        assert dll.fixture_submit() == 0
        texel, depth = (C.c_float * 4)(), (C.c_float * 1)()
        assert dll.fixture_read_texel(a, texel) == 0 and dll.fixture_read_depth(d, depth) == 0
        check(f'RTX: colour creation clear recorded {list(texel)}', list(texel) == [0.25, 0.5, 0.75, 1.0])
        check(f'RTX: depth creation clear recorded {depth[0]}', depth[0] == 1.0)
        assert dll.fixture_paint(a, 0.125) == 0
        assert dll.fixture_begin() == 0
        call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 3, 'rdx': 1})
        assert dll.fixture_submit() == 0
        dll.fixture_read_texel(a, texel)
        check('RTX: second selection keeps contents (no re-clear)', list(texel) == [0.125] * 4)
        # Stock-only selection needs no recording.
        put(CTX + 0x124D0, U64.pack(STOCK_RT) + U64.pack(0))
        traps.clear()
        call(PE(mod.SELECT), {'rdi': ctx, 'rsi': 1, 'rdx': 0})
        check('SELECT stock-only passes without recording', not traps)
        # Render scope over live targets: mixed refused, native accepted.
        width = C.c_uint32()
        put(CTX + 0x124D0, U64.pack(COLOR_A) + U64.pack(STOCK_RT))
        assert dll.fixture_begin() == 0
        check('begin_rendering refuses a mixed stock/native pass', dll.fixture_render_scope(img, ctx, C.byref(width)) == 1)
        put(CTX + 0x124D0, U64.pack(COLOR_A) + U64.pack(COLOR_B))
        check('begin_rendering over native colour x2 + depth (first-use discard of B)',
              dll.fixture_render_scope(img, ctx, C.byref(width)) == 0 and width.value == 64)
        assert dll.fixture_submit() == 0
        dll.fixture_read_texel(a, texel)
        check('RTX: LOAD/STORE scope preserved colour A', list(texel) == [0.125] * 4)

        # ---- MATERIALIZE
        mcount = cells(0x78)[0]
        landing[0] = LAND + 0x10
        traps.clear()
        call(PE(mod.CLEAR_CALLS[0][0]) - 6, {'rdi': DCB, 'rsi': STOCK_RT + 0x20, 'rdx': 4, 'rcx': 1,
                                              'r8': 2, 'r9': 3, 'r10': 7})
        check('MATERIALIZE 01989C88 stock: exact regs and stack arg',
              not traps and cells(0x40, 0x48, 0x50, 0x58, 0x60, 0x68, 0x70, 0x78)
              == [DCB, STOCK_RT + 0x20, 4, 1, 2, 3, 7, mcount + 1])
        r = call(PE(mod.CLEAR_CALLS[0][0]) - 6, {'rdi': DCB, 'rsi': COLOR_A + 0x20, 'r10': 7})
        check('MATERIALIZE native view -> focused UD2', r == 0xdead and len(traps) == 1)
        put(REGS - base, U64.pack(TOKEN))
        traps.clear()
        r = call(PE(mod.CLEAR_CALLS[1][0]) - 6, {'rdi': DCB, 'rsi': REGS, 'r10': 9})
        check('deferred clear with TXF1 body -> focused UD2', r == 0xdead and len(traps) == 1)
        put(REGS - base, b'\x11' * 8)
        traps.clear()
        call(PE(mod.CLEAR_CALLS[1][0]) - 6, {'rdi': DCB, 'rsi': REGS, 'r10': 9})
        check('deferred clear stock: exact args', not traps and cells(0x48, 0x70, 0x78) == [REGS, 9, mcount + 2])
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
