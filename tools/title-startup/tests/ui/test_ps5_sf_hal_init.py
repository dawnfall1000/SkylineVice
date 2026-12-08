"""Exercise the Scaleform HAL init owner (r78) on real retail bytes.

1. Byte preflight of both patch windows and every anchor against the ELF
   (and optionally a baseline PE), plus disjointness with the ordered-UI
   windows.
2. The installer; damaged window bytes are rejected.
3. The real x64 thunks, entered from the real retail code: InitHAL's step-six
   slice 02F37B53..02F37B71 (mov rsi,[rbx+9BA0]; call 02C16B20; test al; jz
   02F37C77) and the whole mesh-cache initialise 02C16B20..02C16BE4, and the
   head of the mesh re-configuration 08CF8DA0..08CF8E16, into the real Rust
   bridge (`ui/startup_sf_hal_init.rs` built with `--cfg sf_hal_init_fixture`:
   real admission, guest reads, registry and status protocol; only the
   renderer-device probe is a fixture switch). The callees of 02C16B20
   (02C16BF0 staging, 02C16C50 quad stream, 02C169E0 pages, 08CF6BF0
   teardown) are recording stubs with selectable results.

Usage: py -3.12 test_ps5_sf_hal_init.py [--out DIR] [--elf PATH] [--pe PATH]
Needs SKYLINEVICE_RUNTIME_SYMBOLS (svsym with the r78 names) and the
arena-host deps (anyhow, sv_core rlibs) under CARGO_TARGET_DIR/debug/deps.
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
import os
import struct
import subprocess
from pathlib import Path

import installers.ui.attach_ps5_sf_hal_init as mod
import installers.ui.attach_ps5_ui_context as ui
from installers.sched.attach_ps5_row188_189 import _pe as PE
from installers.symbols import sym

ROOT = _SV_ROOT
SRC = ROOT / 'crates/skylinevice-arena-host/src/ui/startup_sf_hal_init.rs'
MAIN_REPO = Path('D:/SkylineVice')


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


def preflight(elf, pe=None):
    for va, raw in mod.windows():
        raw = bytes.fromhex(raw)
        assert elf.read(va, len(raw)) == raw, f'ELF differs at {va:#x}'
        if pe is not None:
            assert pe.read(PE(va), len(raw)) == raw, f'PE differs at {va:#x}'
    # The cut sits after the full prologue: [rbp+8] is the caller's return.
    assert elf.read(sym('InitializeRetailScaleformHalMeshCache'), 9 + 16)[9:] == bytes.fromhex(mod.MESH_SITE[1])
    # InitHAL's call reaches 02C16B20 and returns to the admitted word.
    call = sym('ResumeRetailScaleformHalInitAfterMeshCache') - 5
    rel, = struct.unpack('<i', elf.read(call + 1, 4))
    assert call + 5 + rel == sym('InitializeRetailScaleformHalMeshCache')
    # Original failure branch target of the replaced je.
    je = mod.MESH_SITE[0] + 3
    rel, = struct.unpack('<i', elf.read(je + 2, 4))
    assert je + 6 + rel == mod.MESH_FAILURE
    jz = mod.PARAMS_SITE[0] + 8
    assert jz + 2 + elf.read(jz + 1, 1)[0] == mod.PARAMS_STORE_ONLY
    # Disjoint from every ordered-UI window and from each other.
    owned = [(va, sig) for va, sig, *_ in (*ui.CALLS, *ui.LEGACY_FRONTIERS, *ui.RING_FRONTIERS, ui.VIEWPORT_DRAW,
                                            *ui.CHILD_VIEWPORT_SITES, *ui.CHILD_BEGIN_SITES, ui.END_JOIN,
                                            ui.TEMP_ACQUIRE, ui.TEMP_BEGIN_SITE, ui.RESTORE_POP_SITE,
                                            ui.RESTORE_POSITION_SITE, ui.SURFACE_DRAW, ui.RETURN)]
    owned += [mod.MESH_SITE, mod.PARAMS_SITE]
    spans = sorted((va, va + len(bytes.fromhex(sig))) for va, sig in owned)
    assert all(end <= nxt for (_, end), (nxt, _) in zip(spans, spans[1:])), spans
    return len(mod.windows())


def install(read_bytes):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        assert read_bytes(rva, len(bytes.fromhex(original))) == bytes.fromhex(original)
        patches[rva] = (target, bytes.fromhex(original))

    n = mod.install_sf_hal_init(code, 0x10100000,
                                lambda name: imports.setdefault(name, 0x10110000 + 8 * len(imports)),
                                patch, read_bytes)
    return n, code, imports, patches


def damaged(elf):
    for va, raw in mod.windows():
        size = len(bytes.fromhex(raw))

        def read(rva, count, va=va, size=size):
            data = bytearray(elf.read(rva - 0x10000, count))
            if rva <= PE(va) < rva + count:
                data[PE(va) - rva] ^= 0xFF
            return bytes(data)
        try:
            install(read)
        except ValueError:
            continue
        raise AssertionError(f'damaged window {va:#x} accepted')
    return len(mod.windows())


def frontier_log_shape():
    """Ring frontiers log their ELF site through op 2 before the focused UD2."""
    base, iat = 0x0F00_0000, 0x0E00_0000
    for row in ui.RING_FRONTIERS:
        va = row[0]
        marker = b'\xba' + struct.pack('<I', va) + b'\xbe\x02\x00\x00\x00'
        try:
            plain = ui.build_frontier(base, row, ring=True)
        except ValueError:
            unlock = True  # r101 cache-unlock rows exist only with the sf-hal bridge
        else:
            unlock = False
            assert marker not in bytes(plain.finish())
        t = ui.build_frontier(base, row, ring=True, log_iat=iat)
        # only the logger's jmp (r125: status 1 continues stock, 2 rejects)
        assert [target for _, target in t.fixups].count('reject') == 1, (hex(va), unlock)
        code = bytes(t.finish())
        assert code.count(marker) == 1 and code.endswith(b'\x0f\x0b'), hex(va)
        at = code.index(marker) + len(marker)
        call = code.index(b'\xff\x15', at)
        assert base + call + 6 + struct.unpack_from('<i', code, call + 2)[0] == iat
    return len(ui.RING_FRONTIERS)


FIXTURE_ROOT = r'''
#![allow(dead_code, unexpected_cfgs)]
#[path = "{src}"]
mod startup_sf_hal_init;
use std::sync::atomic::Ordering;

#[unsafe(no_mangle)]
pub extern "C" fn fixture_set_device(live: u32) {{
    startup_sf_hal_init::fixture::DEVICE.store(live != 0, Ordering::SeqCst)
}}
'''


def build_dll(out, deps):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    root = out / 'sf_hal_init_fixture.rs'
    root.write_text(FIXTURE_ROOT.format(src=str(SRC).replace('\\', '/')))
    anyhow = sorted(deps.glob('libanyhow-*.rlib'))[-1]
    sv_core = sorted(deps.glob('libsv_core-*.rlib'), key=lambda p: p.stat().st_mtime)[-1]
    subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
                    '--cfg', 'sf_hal_init_fixture', '--crate-name', 'sf_hal_init_fixture', str(root),
                    '--extern', f'anyhow={anyhow}', '--extern', f'sv_core={sv_core}',
                    '-L', f'dependency={deps}', '--out-dir', str(out)], check=True)
    return out / 'sf_hal_init_fixture.dll'


def run_fixture(elf, dll_path):
    n, code, imports, patches = install(lambda rva, count: elf.read(rva - 0x10000, count))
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
        return struct.unpack(fmt, C.string_at(base + rva, struct.calcsize(fmt)))[0]

    def setq(rva, value):
        put(rva, struct.pack('<Q', value & (2**64 - 1)))

    def absjmp(target):
        return '48b8' + struct.pack('<Q', base + target).hex() + 'ffe0'

    def store_rax(cell):
        return '48a3' + struct.pack('<Q', base + cell).hex()

    scene = 0x10100000
    cells = 0x10130000          # stub captures and landing ids
    heap = 0x10140000
    rspcell, regcell, entry, landing = 0x10132000, 0x10132100, 0x10133000, 0x10134000
    commit(cells, 0x10000)
    commit(heap, 0x20000)

    # Real retail code.
    init_lo, init_hi = sym('ResumeRetailScaleformHalInitAfterMeshCache') - 0x16, sym('ResumeRetailScaleformHalInitAfterMeshCache') + 8
    put(PE(init_lo), elf.read(init_lo, init_hi - init_lo))
    mesh_fn = sym('InitializeRetailScaleformHalMeshCache')
    put(PE(mesh_fn), elf.read(mesh_fn, 0x02C16BE4 - mesh_fn))
    params_fn = mod.PARAMS_REBUILD - 0x76     # 08CF8DA0
    assert elf.read(params_fn, 4) == bytes.fromhex('554889e5')
    put(PE(params_fn), elf.read(params_fn, mod.PARAMS_REBUILD - params_fn))
    # Landing pads: id cell then the common landing.
    ids = {'init_ok': 1, 'init_fail': 2, 'other': 3, 'rebuild': 4, 'store_only': 5}
    pads = {'init_ok': PE(init_hi), 'init_fail': PE(sym('RetailScaleformHalInitFailurePath')),
            'rebuild': PE(mod.PARAMS_REBUILD), 'store_only': PE(mod.PARAMS_STORE_ONLY)}
    for name, rva in pads.items():
        put(rva, '48c7c0' + struct.pack('<I', ids[name]).hex() + store_rax(cells + 0x100) + absjmp(landing))
    # Stubs: record args, count, return the configured AL.
    stubs = {0x02C16BF0: ('staging', ('f8', 'f0', 'd0')), 0x02C16C50: ('quad', ('f8',)),
             0x02C169E0: ('pages', ('f8', 'f0')), 0x08CF6BF0: ('teardown', ('f8',))}
    slots = {}
    for i, (va, (name, regs)) in enumerate(stubs.items()):
        cell = cells + 0x200 + 0x40 * i
        slots[name] = cell
        body = ''
        for k, reg in enumerate(regs):
            body += '4889' + reg + store_rax(cell + 8 * k)
        body += '48b8' + struct.pack('<Q', base + cell + 0x30).hex() + '48ff00'   # count++
        body += '48b8' + struct.pack('<Q', base + cell + 0x38).hex() + '8a00c3'   # al = result; ret
        put(PE(va), body)

    def result(name, value):
        put(slots[name] + 0x38, bytes((value,)))

    def count(name):
        return mem(slots[name] + 0x30)

    # Unrelated caller of 02C16B20: call it, store rax, land.
    other = 0x10135000
    put(other, 'e8' + struct.pack('<i', PE(mesh_fn) - other - 5).hex() + store_rax(cells + 0x108)
        + '48c7c0' + struct.pack('<I', ids['other']).hex() + store_rax(cells + 0x100) + absjmp(landing))

    # Thunks and IAT.
    put(scene, code)
    for name, rva in imports.items():
        setq(rva, C.cast(getattr(dll, name.decode()), C.c_void_p).value)
    for addr, (target, raw) in patches.items():
        put(addr, b'\xe9' + struct.pack('<i', target - addr - 5) + b'\x90' * (len(raw) - 5))
    starts = sorted(t for t, _ in patches.values())
    ends = starts[1:] + [scene + len(code)]
    reject = {s: e - 2 for s, e in zip(starts, ends)}
    for s, e in reject.items():
        assert C.string_at(base + e, 2) == b'\x0f\x0b', 'thunk must end in UD2'

    sentinels = {'rbp': 0x2222, 'r12': 0x3333, 'r13': 0x4444, 'r14': 0x5555}
    movs = {'rbx': '48bb', 'rbp': '48bd', 'r12': '49bc', 'r13': '49bd', 'r14': '49be', 'r15': '49bf',
            'rdi': '48bf', 'rsi': '48be'}

    def runner(target, regs):
        t = '5657535541544155415641574883ec28'
        t += '48b8' + struct.pack('<Q', base + rspcell).hex() + '488920'
        t += '4881ec00200000' + '4883e4f0'
        for reg, value in {**sentinels, **regs}.items():
            t += movs[reg] + struct.pack('<Q', value & (2**64 - 1)).hex()
        t += absjmp(target)
        put(entry, t)
        land = ''
        for i, store in enumerate(('4889d8', '4889e8', '4c89e0', '4c89e8', '4c89f0', '4c89f8')):
            land += store + store_rax(regcell + 8 * i)
        land += '48b9' + struct.pack('<Q', base + rspcell).hex() + '488b21'
        land += '4883c428415f415e415d415c5d5b5f5ec3'
        put(landing, land)

    caught = []
    trap_ty = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    add_handler, remove_handler = kernel.AddVectoredExceptionHandler, kernel.RemoveVectoredExceptionHandler
    add_handler.argtypes, add_handler.restype = (C.c_ulong, trap_ty), C.c_void_p
    remove_handler.argtypes = (C.c_void_p,)
    expect = {'pc': None}

    @trap_ty
    def handler(p):
        record, context = p[:2]
        code_ = C.c_uint32.from_address(record).value
        pc = C.c_uint64.from_address(context + 0xf8)
        if expect['pc'] is None or pc.value != expect['pc'] or code_ != 0xc000001d:
            if code_ in (0xc0000005, 0xc000001d, 0xc0000096):
                print(f'unexpected exception {code_:#x} at base+{pc.value - base:#x}', flush=True)
            return 0
        caught.append(pc.value)
        put(cells + 0x100, struct.pack('<Q', 0xDEAD))
        pc.value = base + landing
        return -1

    token = add_handler(1, handler)
    assert token

    def go(target, regs, trap=None):
        runner(target, regs)
        expect['pc'] = None if trap is None else base + trap
        before = len(caught)
        setq(cells + 0x100, 0)
        C.CFUNCTYPE(C.c_uint64)(base + entry)()
        if trap is None:
            assert len(caught) == before
        else:
            assert len(caught) == before + 1, 'expected focused UD2'
        expect['pc'] = None
        landed = mem(cells + 0x100)
        got = dict(zip(('rbx', 'rbp', 'r12', 'r13', 'r14', 'r15'), (mem(regcell + 8 * i) for i in range(6))))
        return landed, got

    hal = heap + 0x100
    mesh = hal + 0x9BA8
    formats = hal + 0x11C8
    image = base

    def reset_hal(ctx=0, hal_vptr=None):
        put(hal, bytes(0xA000))
        setq(hal, base + PE(0x0A3E60E0) if hal_vptr is None else hal_vptr)
        setq(hal + 0x9BA0, ctx)
        setq(mesh, base + PE(0x0A3E5500))
        setq(mesh + 0x10, base + heap + 0x10000)      # CPU heap
        setq(mesh + 0x20, 0x200000)                   # page bytes (ctor 03F78E53)
        setq(mesh + 0x40, 0x1800)
        setq(mesh + 0x48, 0x40000)
        put(mesh + 0x50, struct.pack('<I', 8))
        for name in ('staging', 'quad', 'pages', 'teardown'):
            put(slots[name], bytes(0x38))
            result(name, 1)

    init_regs = lambda: {'rbx': base + hal, 'r15': base + formats}
    try:
        # S1: InitHAL edge, null context, native renderer present: the original body
        # allocates staging/quad/pages and its own result passes InitHAL step six.
        dll.fixture_set_device(1)
        reset_hal()
        landed, got = go(PE(init_lo), init_regs())
        assert landed == ids['init_ok'], landed
        assert mem(mesh + 0xB0) == 0, 'console context slot must stay null'
        assert mem(mesh + 0xB8) == base + formats
        assert count('staging') == 1 and mem(slots['staging']) == base + mesh + 0x68
        assert mem(slots['staging'] + 8) == base + heap + 0x10000
        assert count('quad') == 1 and mem(slots['quad']) == base + mesh
        assert count('pages') == 1 and mem(slots['pages'] + 8) == 0x200000
        assert count('teardown') == 0
        assert got['r12'] == 0x3333 and got['r13'] == 0x4444 and got['r14'] == 0x5555
        print('S1 null context: bound natively, original body ran (staging, quad, pages), InitHAL step six passed')

        # S2: same admission, real page creation fails -> original teardown and InitHAL failure.
        reset_hal()
        result('pages', 0)
        landed, _ = go(PE(init_lo), init_regs())
        assert landed == ids['init_fail'] and count('teardown') == 1 and mem(slots['teardown']) == base + mesh
        reset_hal()
        result('quad', 0)
        landed, _ = go(PE(init_lo), init_regs())
        assert landed == ids['init_fail'] and count('pages') == 0 and count('teardown') == 1
        print('S2 real allocation failures keep the original teardown and InitHAL failure path')

        # S3: no native renderer -> original refusal (teardown, InitHAL failure), nothing allocated.
        dll.fixture_set_device(0)
        reset_hal()
        landed, _ = go(PE(init_lo), init_regs())
        assert landed == ids['init_fail'] and count('staging') == 0 and count('teardown') == 1
        dll.fixture_set_device(1)
        print('S3 without a native renderer the original refusal is taken')

        # S4: live console context -> exact original path (context stored at +B0).
        reset_hal(ctx=0x1234)
        landed, _ = go(PE(init_lo), init_regs())
        assert landed == ids['init_ok'] and mem(mesh + 0xB0) == 0x1234 and count('staging') == 1
        print('S4 live context replays the original store and body')

        # S5 (r125): an identity mismatch on the InitHAL edge is described once;
        # the cache is bound natively and the original body runs as in S1.
        reset_hal(hal_vptr=0x1111)
        landed, _ = go(PE(init_lo), init_regs())
        assert landed == ids['init_ok'] and count('staging') == 1 and count('teardown') == 0
        assert mem(mesh + 0xB0) == 0
        print('S5 foreign HAL identity is logged, bound natively, original body ran')

        # S6: another caller with a null context -> original je to the failure (returns 0).
        reset_hal()
        landed, _ = go(other, {'rdi': base + mesh, 'rsi': 0})
        assert landed == ids['other'] and mem(cells + 0x108) & 0xff == 0
        assert count('teardown') == 1 and count('staging') == 0 and mem(mesh + 0xB0) == 0
        print('S6 unrelated caller with a null context keeps the original refusal')

        # Re-configuration 08CF8DA0: bound cache rebuilds, unbound stores only, live ctx stock.
        params = heap + 0x8000
        put(params, bytes(0x48))
        put(params + 0x20, struct.pack('<Q', 0x200000))
        reset_hal()
        go(PE(init_lo), init_regs())                       # bind (S1 path)
        landed, _ = go(PE(params_fn), {'rdi': base + mesh, 'rsi': base + params})
        assert landed == ids['rebuild'], landed
        other_hal = heap + 0x10100 - 0x100
        other_mesh = other_hal + 0x9BA8
        commit(other_mesh, 0x100)
        put(other_mesh, bytes(0x100))
        landed, _ = go(PE(params_fn), {'rdi': base + other_mesh, 'rsi': base + params})
        assert landed == ids['store_only'], landed
        setq(other_mesh + 0xB0, 0x77)
        landed, _ = go(PE(params_fn), {'rdi': base + other_mesh, 'rsi': base + params})
        assert landed == ids['rebuild'], landed
        print('P1 re-configuration: bound cache rebuilds, unbound stores only, live context unchanged')
        print('all Scaleform HAL init thunk fixtures passed')
    finally:
        remove_handler(token)
    return n


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--out', default=str(MAIN_REPO / 'target/wk-r78-sfhal/fixture'))
    ap.add_argument('--elf', default=str(MAIN_REPO / '_decomp/ps5-retail/eboot.elf'))
    ap.add_argument('--pe')
    ap.add_argument('--deps', default=str(Path(os.environ.get('CARGO_TARGET_DIR', MAIN_REPO / 'target/wk-r78-sfhal')) / 'debug/deps'))
    args = ap.parse_args()
    assert os.environ.get('SKYLINEVICE_RUNTIME_SYMBOLS'), 'set SKYLINEVICE_RUNTIME_SYMBOLS to the r78 svsym'
    elf = Elf(args.elf)
    print(f'preflight: {preflight(elf, Image(args.pe) if args.pe else None)} windows match the ELF')
    print(f'damaged windows rejected: {damaged(elf)}')
    print(f'ring frontiers with site logger: {frontier_log_shape()}')
    dll = build_dll(args.out, Path(args.deps))
    run_fixture(elf, dll)


if __name__ == '__main__':
    main()
