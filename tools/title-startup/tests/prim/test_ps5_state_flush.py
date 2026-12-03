"""State-flush owner entries (00129BB0, 002EC680): byte preflight, CFG interior check on the
original ELF, staged-PE install and corruption refusal, and the emitted x64 thunks driving the
real startup_state_flush.rs (std-only fixture DLL).

  py -3.12 tools/title-startup/tests/prim/test_ps5_state_flush.py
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


import ctypes as C
import mmap
import struct
import subprocess
import sys

import capstone

import installers.prim.attach_ps5_state_flush as mod
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
# Untracked inputs (original ELF, staged PEs) live in the main checkout when run from a worktree.
DATA_ROOT = ROOT if (ROOT / '_decomp/ps5-retail/eboot.elf').exists() else _SV_Path('D:/SkylineVice')
OUT = DATA_ROOT / 'target/wk-r21-p7'
STAGES = ('ps5-boot-current', 'ps5-boot-native-menu-regular-ui-smh-pe')
U64, I32 = struct.Struct('<Q'), struct.Struct('<i')
PE = lambda va: va + 0x10000
FUNCS = {0x00129BB0: 0x1980, 0x002EC680: 0x2200}  # IDA function sizes (flush); bind builder scan bound


def preflight():
    with (DATA_ROOT / '_decomp/ps5-retail/eboot.elf').open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, raw in mod.WINDOWS + mod.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2) == bytes.fromhex(raw), hex(va)
        md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
        windows = [(va, va + len(raw) // 2) for va, raw in mod.WINDOWS]
        scanned = 0
        for start, size in FUNCS.items():
            for ins in md.disasm(elf_bytes(elf, start, size), start):
                scanned += 1
                if ins.mnemonic.startswith('j') or ins.mnemonic == 'call':
                    try:
                        target = int(ins.op_str, 16)
                    except ValueError:
                        continue
                    for lo, hi in windows:
                        assert not (lo < target < hi), f'{ins.address:#x} branches into window {lo:#x}'
        for lo, hi in windows:
            starts = {i.address for i in md.disasm(elf_bytes(elf, lo, 0x40), lo)}
            assert hi in starts, f'window {lo:#x}..{hi:#x} not on an instruction boundary'
    print(f'ELF: {len(mod.WINDOWS)} windows + {len(mod.ANCHORS)} anchors match; {scanned} instructions scanned, '
          'no branch into a window interior', flush=True)
    for stage in STAGES:
        with (DATA_ROOT / 'target' / stage / 'retail.exe').open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            read = lambda r, n: pe_bytes(pe, r, n)
            scene, patches = bytearray(), []
            n = mod.install_state_flush(scene, 0x20000000, lambda name: 0x30000000, lambda *p: patches.append(p), read)
            assert n == 2 and len(patches) == 2, n
            for wrong, raw in mod.WINDOWS + mod.ANCHORS:
                def corrupt(r, k, wrong=wrong):
                    data = bytearray(read(r, k))
                    if r <= PE(wrong) < r + k:
                        data[PE(wrong) - r] ^= 0xff
                    return bytes(data)
                rec, frag = [], bytearray()
                try:
                    mod.install_state_flush(frag, 0x20000000, lambda name: 0x30000000, lambda *p: rec.append(p), corrupt)
                except ValueError:
                    assert not rec and not frag
                else:
                    raise AssertionError(f'corrupt byte at {wrong:#x} admitted')
        print(f'{stage}: 2 windows match, {len(scene)} thunk bytes, every corrupted window/anchor refused', flush=True)


def build_dll():
    OUT.mkdir(parents=True, exist_ok=True)
    subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
                    '--crate-name', 'state_flush_fixture',
                    str(ROOT / 'crates/skylinevice-arena-host/tests/startup_state_flush_fixture.rs'),
                    '--out-dir', str(OUT)], check=True)
    return OUT / 'state_flush_fixture.dll'


def run_thunks(dll_path):
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.GetProcAddress.argtypes = [C.c_void_p, C.c_char_p]
    k.GetProcAddress.restype = C.c_void_p
    dll = C.CDLL(str(dll_path))
    base = k.VirtualAlloc(None, 0x0A000000, 0x2000, 0x40)
    assert base

    def commit(rva, size):
        assert k.VirtualAlloc(base + (rva & ~0xfff), ((rva & 0xfff) + size + 0xfff) & ~0xfff, 0x1000, 0x40)

    def put(rva, data):
        C.memmove(base + rva, bytes(data), len(data))

    def q(rva):
        return C.c_uint64.from_address(base + rva).value

    SCENE, IAT, DATA, CODE, LAND = 0x09A00000, 0x09B00000, 0x09C00000, 0x09D00000, 0x09E00000
    commit(SCENE, 0x10000); commit(IAT, 0x1000); commit(DATA, 0x80000); commit(CODE, 0x10000); commit(LAND, 0x1000)
    elf = (DATA_ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for va, raw in mod.WINDOWS + mod.ANCHORS:
        commit(PE(va) - 16, 64)
        put(PE(va), elf_bytes(elf, va, len(raw) // 2))
    handle = C.c_void_p(dll._handle)
    slots = {}
    for i, name in enumerate(mod.EXPORTS):
        addr = k.GetProcAddress(handle, name)
        assert addr, name
        put(IAT + 8 * i, U64.pack(addr))
        slots[name] = IAT + 8 * i
    scene = bytearray()

    def retarget(site, original, target, opcode):
        exp = bytes.fromhex(original)
        assert C.string_at(base + site, len(exp)) == exp, hex(site)
        put(site, (opcode + I32.pack(target - site - 5)).ljust(len(exp), b'\x90'))

    read = lambda r, n: C.string_at(base + r, n)
    assert mod.install_state_flush(scene, SCENE, lambda n: slots[n], retarget, read) == 2
    put(SCENE, scene)

    CELLS = DATA + 0x70000
    CTX_A, CTX_B = DATA + 0x10000, DATA + 0x40000

    def rip_store(code, at, prefix, cell):
        end = at + len(code) + len(prefix) + 4
        code += prefix + I32.pack(cell - end)

    # Stock body after the replayed 8-byte prologue: record rdi, rsi, count, then pop r14 r15 rbp; ret.
    for i, site in enumerate((mod.SITE_FLUSH, mod.SITE_SH_BIND)):
        rva, cell, code = PE(site) + 8, CELLS + 0x40 * i, bytearray()
        rip_store(code, rva, bytes.fromhex('48893d'), cell)
        rip_store(code, rva, bytes.fromhex('488935'), cell + 8)
        rip_store(code, rva, bytes.fromhex('48ff05'), cell + 16)
        code += bytes.fromhex('415e415f5dc3')
        put(rva, code)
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

    RES = DATA + 0x7F000
    SENT = {'rbx': 0x1111111111111111, 'r12': 0x1212121212121212, 'r13': 0x1313131313131313,
            'r14': 0x1414141414141414, 'r15': 0x1515151515151515}

    def call(entry_rva, rdi, rsi):
        code = bytearray.fromhex('535556574154415541564157' + '4881ec58010000')
        for reg, op in (('rbx', '48bb'), ('r12', '49bc'), ('r13', '49bd'), ('r14', '49be'), ('r15', '49bf')):
            code += bytes.fromhex(op) + U64.pack(SENT[reg])
        code += bytes.fromhex('48bf') + U64.pack(base + rdi) + bytes.fromhex('48be') + U64.pack(rsi)
        at = CODE + len(code)
        code += b'\xe8' + I32.pack(entry_rva - (at + 5))
        code += bytes.fromhex('49bb') + U64.pack(base + RES)
        code += bytes.fromhex('49891b' '4d896308' '4d896b10' '4d897318' '4d897b20')
        code += bytes.fromhex('4881c458010000415f415e415d415c5f5e5d5bc3')
        put(CODE, code)
        out = C.CFUNCTYPE(C.c_uint64)(base + CODE)()
        saved = [q(RES + 8 * i) for i in range(5)]
        return out, saved

    results = []

    def check(name, cond):
        results.append((name, bool(cond)))
        print(('ok   ' if cond else 'FAIL ') + name, flush=True)

    k.AddVectoredExceptionHandler(1, veh)
    dll.fixture_open_scope.argtypes = [C.c_size_t]
    dll.fixture_counter.argtypes = [C.c_uint32]
    dll.fixture_counter.restype = C.c_uint64
    stock = lambda i: (q(CELLS + 0x40 * i), q(CELLS + 0x40 * i + 8), q(CELLS + 0x40 * i + 16))
    sites = ((0, mod.SITE_FLUSH), (1, mod.SITE_SH_BIND))
    sentinels = list(SENT.values())

    for i, site in sites:
        name = f'{site:08X}'
        # 1. no scope -> stock body replays the original prologue and sees the original registers.
        out, saved = call(PE(site), CTX_A, 0x20800000)
        check(f'{name} no scope: stock body ran once with rdi/rsi', stock(i) == (base + CTX_A, 0x20800000, 1))
        check(f'{name} no scope: callee-saved registers preserved', saved == sentinels)
        # 2. native scope -> console packaging skipped, no stock body, registers preserved.
        dll.fixture_open_scope(base + CTX_A)
        out, saved = call(PE(site), CTX_A, 0x20800000)
        check(f'{name} native scope: stock body skipped', stock(i)[2] == 1)
        check(f'{name} native scope: callee-saved registers preserved', saved == sentinels)
        # 3. scope for a different ctx -> stock.
        out, saved = call(PE(site), CTX_B, 7)
        check(f'{name} other ctx: stock', stock(i) == (base + CTX_B, 7, 2))
        # 4. pending deferred operations inside a scope -> focused UD2 landing, registers restored.
        C.c_uint32.from_address(base + CTX_A + 0x1E690).value = 5
        landing[0] = LAND
        n_traps = len(traps)
        out, saved = call(PE(site), CTX_A, 1)
        check(f'{name} pending deferred ops: focused stop', len(traps) == n_traps + 1 and out == 0xdead and stock(i)[2] == 2)
        C.c_uint32.from_address(base + CTX_A + 0x1E690).value = 0
        dll.fixture_close_scope()
    # The landing stub clobbers the wrapper's frame (it only sets eax and returns), so the counters
    # are the authoritative record across the whole run.
    counts = (dll.fixture_counter(0), dll.fixture_counter(1), dll.fixture_counter(2))
    check('bridge counters stock/native/stop = 4/2/2', counts == (4, 2, 2))
    failed = [n for n, ok in results if not ok]
    print(f'{len(results) - len(failed)}/{len(results)} thunk checks passed', flush=True)
    return not failed


if __name__ == '__main__':
    preflight()
    sys.exit(0 if run_thunks(build_dll()) else 1)
