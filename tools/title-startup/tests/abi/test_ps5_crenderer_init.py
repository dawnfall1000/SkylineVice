"""Exercise the CRenderer-init key-buffer transfer owner end to end.

1. Byte preflight of both patch windows and every anchor against the ELF, the
   baseline PE and the last staged PE.
2. The installer on both PEs; every damaged window/anchor byte is rejected.
3. The real x64 thunks, entered from the real retail code (06F6C42A..06F6C4A7
   builds the stock copy records; 064DB8C8..064DB8E4 is the shutdown block),
   into the real Rust bridge (`startup_crenderer_init.rs` built with
   `--cfg crenderer_init_fixture`: real admission, guest reads and status
   protocol; the prim_misc registry and the renderer upload queue are a
   test-set native auxiliary and a byte capture). The stock 0026A900 and
   00C95770 are recording stubs.

The Vulkan transfer itself is covered by the Rust test
`startup_crenderer_init::tests::transfers_engine_bytes_into_a_storage_root`
(RTX 5080) in the arena-host crate.

Usage: py -3.12 test_ps5_crenderer_init.py [--out DIR] [--attach-scratch DIR]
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
import sys
from pathlib import Path

import installers.abi.attach_ps5_crenderer_init as mod
from installers.sched.attach_ps5_row188_189 import _pe as PE

ROOT = _SV_ROOT
DEPS = ROOT / 'target/arena-host/release/deps'
SRC = ROOT / 'crates/skylinevice-arena-host/src/startup_crenderer_init.rs'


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


def preflight(elf, images):
    for va, raw in mod.windows():
        raw = bytes.fromhex(raw)
        assert elf.read(va, len(raw)) == raw, f'ELF differs at {va:#x}'
        for name, image in images.items():
            assert image.read(PE(va), len(raw)) == raw, f'{name} PE differs at {va:#x}'
    return len(mod.windows())


def install(read_bytes):
    code, imports, patches = bytearray(), {}, {}

    def patch(rva, original, target, opcode):
        assert rva not in patches and opcode == b'\xe9'
        assert read_bytes(rva, len(bytes.fromhex(original))) == bytes.fromhex(original)
        patches[rva] = (target, bytes.fromhex(original))

    n = mod.install_crenderer_init(code, 0x10100000,
                                   lambda name: imports.setdefault(name, 0x10110000 + 8 * len(imports)),
                                   patch, read_bytes)
    return n, code, imports, patches


FIXTURE_ROOT = r'''
#![allow(dead_code, unexpected_cfgs)]
#[path = "{src}"]
mod startup_crenderer_init;
use startup_crenderer_init::{{key_transfer, owner}};
use std::sync::atomic::Ordering;

#[unsafe(no_mangle)]
pub extern "C" fn fixture_set_native(aux: usize) {{ owner::NATIVE_AUX.store(aux, Ordering::SeqCst) }}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_quiesced() -> usize {{ owner::QUIESCED.swap(0, Ordering::SeqCst) }}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_transfers(image: usize) -> u64 {{ key_transfer(image).map_or(0, |t| t.transfers) }}
#[unsafe(no_mangle)]
pub extern "C" fn fixture_capture(out: *mut u8, cap: usize) -> usize {{
    let bytes = owner::CAPTURE.lock().unwrap();
    let n = bytes.len().min(cap);
    unsafe {{ std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, n) }};
    bytes.len()
}}
'''


def build_dll(out):
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    root = out / 'crenderer_init_fixture.rs'
    root.write_text(FIXTURE_ROOT.format(src=str(SRC).replace('\\', '/')))
    anyhow = next(DEPS.glob('libanyhow-f75d33db06c286de.rlib'))
    subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
                    '--cfg', 'crenderer_init_fixture', '--crate-name', 'crenderer_init_fixture', str(root),
                    '--extern', f'anyhow={anyhow}', '-L', f'dependency={DEPS}', '--out-dir', str(out)],
                   check=True)
    return out / 'crenderer_init_fixture.dll'


def run_fixture(elf, baseline, dll_path):
    n, code, imports, patches = install(baseline.read)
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

    scene = 0x10100000
    tls_cell, tls_block, ctx = 0x10130000, 0x10131000, 0x10140000
    cap = 0x10138000  # stub captures
    heap = 0x10170000
    rspcell, regcell, entry, landing = 0x10132000, 0x10132100, 0x10133000, 0x10134000
    commit(0x10130000, 0x10000)
    commit(ctx, 0x20000)
    commit(heap, 0x10000)

    # Real retail code: copy-record builder + call site, and the shutdown block.
    put(PE(0x06F6C42A), elf.read(0x06F6C42A, 0x06F6C4AC - 0x06F6C42A))
    put(PE(0x064DB8C8), elf.read(0x064DB8C8, 0x064DB8E4 - 0x064DB8C8))
    # Guest TLS `mov rax, fs:0` -> `mov rax, [rip+tls_cell]`.
    assert elf.read(0x06F6C42A, 9) == bytes.fromhex('64488b042500000000')
    put(PE(0x06F6C42A), b'\x48\x8b\x05' + struct.pack('<i', tls_cell - PE(0x06F6C42A) - 7) + b'\x90\x90')
    setq(tls_cell, base + tls_block + 0x800)
    setq(tls_block + 0x800 - 0x28, base + ctx)
    # Continuations land back in the runner.
    put(PE(0x06F6875E), absjmp(landing))
    put(PE(0x064DB8E4), absjmp(landing))
    # Stub 0026A900: record rdi/rsi/rdx/return address and both 0x20-byte records.
    stub = ''
    for i, reg in enumerate(('f8', 'f0', 'd0')):  # mov rax, rdi/rsi/rdx
        stub += '4889' + reg + '48a3' + struct.pack('<Q', base + cap + 8 * i).hex()
    stub += '488b0424' + '48a3' + struct.pack('<Q', base + cap + 0x18).hex()
    for rec, src in ((0x20, 'f0'), (0x40, 'd0')):  # rsi, rdx
        for k in range(4):
            stub += '4889' + src + '488b40' + bytes((8 * k,)).hex() + '48a3' + struct.pack('<Q', base + cap + rec + 8 * k).hex()
    stub += '48b8' + struct.pack('<Q', base + cap + 0x60).hex() + '48ff00'  # count++
    stub += 'b877000000c3'
    put(PE(0x0026A900), stub)
    # Stub 00C95770 (object destroy): record rdi and count.
    put(PE(0x00C95770), '4889f848a3' + struct.pack('<Q', base + cap + 0x68).hex()
        + '48b8' + struct.pack('<Q', base + cap + 0x70).hex() + '48ff00c3')
    commit(PE(0x0BF0FEE8), 8)
    commit(PE(0x0BF0FEF0), 0x2400)
    commit(PE(0x0BF13920), 1)
    commit(PE(0x0A3E9CC0), 8)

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

    # Runner: save host regs, set sentinels in callee-saved regs, jump into
    # the retail block with a big frame; landing records them and returns.
    sentinels = {'rbx': 0x1111, 'rbp': 0x2222, 'r12': 0x3333, 'r13': 0x4444, 'r14': 0x5555, 'r15': 0x6666}
    movs = {'rbx': '48bb', 'rbp': '48bd', 'r12': '49bc', 'r13': '49bd', 'r14': '49be', 'r15': '49bf'}

    def runner(target):
        t = '5657535541544155415641574883ec28'
        t += '48b8' + struct.pack('<Q', base + rspcell).hex() + '488920'
        t += '4881ec00200000' + '4883e4f0'
        for reg, value in sentinels.items():
            t += movs[reg] + struct.pack('<Q', value).hex()
        t += absjmp(target)
        put(entry, t)
        land = ''
        for i, store in enumerate(('4889d8', '4889e8', '4c89e0', '4c89e8', '4c89f0', '4c89f8')):
            land += store + '48a3' + struct.pack('<Q', base + regcell + 8 * i).hex()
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
        # Resume in the landing with the guest frame abandoned.
        pc.value = base + landing
        return -1

    token = add_handler(1, handler)
    assert token

    def go(target, trap=None):
        runner(target)
        expect['pc'] = None if trap is None else base + trap
        before = len(caught)
        put(regcell, b'\0' * 0x30)
        C.CFUNCTYPE(C.c_uint64)(base + entry)()
        if trap is None:
            assert len(caught) == before
            got = [mem(regcell + 8 * i) for i in range(6)]
            assert got == list(sentinels.values()), f'callee-saved registers changed: {got}'
        else:
            assert len(caught) == before + 1, 'expected focused UD2'
        expect['pc'] = None

    image = base
    try:
        obj = heap + 0x100
        aux = obj + 0x40
        header = bytearray(0x40)
        struct.pack_into('<I', header, 8, 256)
        struct.pack_into('<HH', header, 0xC, 0x24, 0x108)
        struct.pack_into('<H', header, 0x10, (0x2D << 7) | 4)
        struct.pack_into('<Q', header, 0x28, base + aux)
        put(obj, header)
        setq(PE(0x0BF0FEE8), base + obj)
        payload = bytes((i * 13 + 5) & 0xff for i in range(0x2400))
        put(PE(0x0BF0FEF0), payload)
        transfer_site = PE(mod.TRANSFER[0])
        retire_site = PE(mod.RETIRE[0])

        # S1: stock-owned buffer -> the real 0026A900 is entered as by the stock call.
        dll.fixture_set_native(C.c_size_t(0))
        put(PE(0x0BF13920), b'\x01')
        go(PE(0x06F6C42A))
        assert mem(cap + 0x60) == 1, 'stock copy builder not entered'
        assert mem(cap) == base + ctx
        assert mem(cap + 0x18) == base + PE(0x06F6C4A0), 'stock return address'
        dst = [mem(cap + 0x20 + 8 * k) for k in range(4)]
        src = [mem(cap + 0x40 + 8 * k) for k in range(4)]
        assert dst[0] & 0xffffffff == 0 and dst[1] == base + obj and dst[2] == 0 and dst[3] == 2**64 - 1, dst
        assert src[0] & 0xffffffff == 1 and src[1] == base + PE(0x0BF0FEF0) and src[2] == 0x2400 and src[3] == 0, src
        assert mem(PE(0x0BF13920), '<B') == 0
        print('S1 stock buffer: real records reach 0026A900 with the stock return address; continuation ran')

        # S2: native buffer -> no stock call, engine bytes captured, continuation ran.
        dll.fixture_set_native(C.c_size_t(base + aux))
        put(PE(0x0BF13920), b'\x01')
        go(PE(0x06F6C42A))
        assert mem(cap + 0x60) == 1, 'stock copy builder must not run for the native buffer'
        buf = C.create_string_buffer(0x2400)
        assert dll.fixture_capture(buf, 0x2400) == 0x2400 and buf.raw == payload
        assert dll.fixture_transfers(C.c_size_t(image)) == 1
        assert mem(PE(0x0BF13920), '<B') == 0
        go(PE(0x06F6C42A))
        assert dll.fixture_transfers(C.c_size_t(image)) == 2
        print('S2 native buffer: 0x2400 engine bytes transferred natively, stock DMA skipped, continuation ran')

        # S3: native buffer with deferred operations pending -> focused UD2 (no stock DMA into a null slot).
        setq(ctx + 0x1E690, 1)
        go(PE(0x06F6C42A), trap=reject[patches[transfer_site][0]])
        assert mem(cap + 0x60) == 1
        setq(ctx + 0x1E690, 0)
        # Changed object geometry on a native buffer -> focused UD2.
        put(obj + 8, struct.pack('<I', 128))
        go(PE(0x06F6C42A), trap=reject[patches[transfer_site][0]])
        put(obj + 8, struct.pack('<I', 256))
        assert mem(cap + 0x60) == 1
        print('S3 native deviations (pending deferred ops, geometry) stop at the thunk UD2')

        # S4: shutdown: the last native transfer is quiesced before 00C95770.
        dll.fixture_quiesced()
        go(PE(0x064DB8C8))
        assert dll.fixture_quiesced() == 0x2400, 'last transfer not quiesced'
        assert mem(cap + 0x70) == 1 and mem(cap + 0x68) == base + obj
        assert mem(PE(0x0BF0FEE8)) == 0
        assert dll.fixture_transfers(C.c_size_t(image)) == 0
        # Null cell: stock null test skips the destroy, no quiesce.
        go(PE(0x064DB8C8))
        assert mem(cap + 0x70) == 1 and dll.fixture_quiesced() == 0
        print('S4 retire: quiesce before the stock destroy (RIP-relative replay), null cell skips')
        print('all CRenderer init thunk fixtures passed')
    finally:
        remove_handler(token)
    return n


def attach_scratch(scratch):
    """Full integrated attach on a scratch copy of attach_ps5_arena.py."""
    scratch = Path(scratch)
    scratch.mkdir(parents=True, exist_ok=True)
    src = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    imp = 'from installers.prim.attach_ps5_prim_agcdirect import EXPORTS as PRIM_AGCDIRECT, install_prim_agcdirect\n'
    assert src.count(imp) == 1
    src = src.replace(imp, imp + 'from installers.abi.attach_ps5_crenderer_init import EXPORTS as CRENDERER_INIT, install_crenderer_init\n')
    names = '+ PRIM_TEXFAMILY + PRIM_MISC + PRIM_AGCDIRECT + ROW180_GPU_SCRATCH + DEFAULT_READERS\n'
    assert src.count(names) == 1
    src = src.replace(names, names.rstrip('\n') + ' + CRENDERER_INIT\n')
    call = '    install_prim_misc(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    assert src.count(call) == 1
    src = src.replace(call, call + '    install_crenderer_init(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n')
    # The scratch copy lives outside the tree; sibling installers come from PYTHONPATH.
    script = scratch / 'attach_ps5_arena_crenderer.py'
    script.write_text(src, encoding='utf-8')
    out = scratch / 'crenderer-attach.exe'
    if out.exists():
        out.unlink()
    env = dict(os.environ, PYTHONPATH=str(ROOT / 'tools/title-startup'))
    subprocess.run([sys.executable, str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(out)],
                   check=True, cwd=ROOT, env=env)
    image = Image(out)
    for va, raw in (mod.TRANSFER, mod.RETIRE):
        got = image.read(PE(va), len(bytes.fromhex(raw)))
        assert got[:1] == b'\xe9', f'no JMP at ELF {va:#x}'
        print(f'attached: ELF {va:#010x} -> {got.hex()}')
    for va, raw in mod.ANCHORS:
        assert image.read(PE(va), len(bytes.fromhex(raw))) == bytes.fromhex(raw), f'anchor {va:#x} changed'
    return out


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--elf', type=Path, default=ROOT / '_decomp/ps5-retail/eboot.elf')
    parser.add_argument('--baseline', type=Path, default=ROOT / 'target/ps5-boot-current/retail.exe')
    parser.add_argument('--stage', type=Path,
                        default=ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe')
    parser.add_argument('--out', type=Path, default=ROOT / 'target/wk-crenderer/fixture')
    parser.add_argument('--dll', type=Path, default=None)
    parser.add_argument('--attach-scratch', type=Path, default=None)
    args = parser.parse_args()
    elf, baseline, stage = Elf(args.elf), Image(args.baseline), Image(args.stage)
    print(f'preflight: {preflight(elf, {"baseline": baseline, "stage": stage})} windows/anchors identical '
          'in ELF, baseline PE and staged PE')
    for name, image in (('baseline', baseline), ('stage', stage)):
        n, code, imports, patches = install(image.read)
        assert n == 2 and len(patches) == 2 and set(imports) == set(mod.EXPORTS)
        print(f'installer on {name} PE: {n} cuts, {len(code)} thunk bytes')
    for va, raw in mod.windows():
        for delta in range(len(bytes.fromhex(raw))):
            def damaged(rva, size, va=va, delta=delta):
                good = baseline.read(rva, size)
                at = PE(va) + delta - rva
                if 0 <= at < size:
                    good = good[:at] + bytes((good[at] ^ 1,)) + good[at + 1:]
                return good
            try:
                install(damaged)
            except (ValueError, AssertionError):
                continue
            raise AssertionError(f'damaged byte accepted at {va:#x}+{delta}')
    print('installer rejects every damaged window and anchor byte')
    run_fixture(elf, baseline, (args.dll or build_dll(args.out)).resolve())
    if args.attach_scratch:
        attach_scratch(args.attach_scratch)
