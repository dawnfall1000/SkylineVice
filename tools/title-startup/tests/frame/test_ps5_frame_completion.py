"""Preflight and execute the frame-completion thunks (handoff-frame-completion.md).

1. Byte-check every patch window against the ELF, the baseline PE and the
   last staged PE.
2. Run the actually emitted AMD64 thunks from synthetic callers with mock
   exports: stock replay (including the RIP-relative relocation), native arm
   and the focused UD2 for every reader, producer and the reset decision.
3. Optionally (--attach) run a scratch copy of attach_ps5_arena.py with this
   installer appended, on a scratch copy of target/ps5-boot-current/retail.exe.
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


import ctypes as c
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from installers.frame.attach_ps5_frame_completion import (
    PRODUCERS, READERS, RESET, WINDOWS, emit_producer, emit_reader, emit_reset,
)
from installers.sched.attach_ps5_row188_189 import _pe
from tests.prim.test_ps5_prim_agcdirect import observations

ROOT = _SV_ROOT
HERE = _SV_START


def preflight():
    ranges = [(va, len(bytes.fromhex(h))) for va, h in WINDOWS]
    stock = [bytes.fromhex(h) for _, h in WINDOWS]
    for path, is_elf in [('_decomp/ps5-retail/eboot.elf', True),
                         ('target/ps5-boot-current/retail.exe', False),
                         ('target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe', False)]:
        actual = observations(ROOT / path, is_elf, ranges)
        assert actual == stock, (path, [a.hex() for a in actual])
        print('bytes ok:', path)
    # Binary32 numerator of the stock rate computation (044A321B -> 09C7C76C).
    (num,) = observations(ROOT / '_decomp/ps5-retail/eboot.elf', True, [(0x09C7C76C, 4)])
    assert struct.unpack('<f', num)[0] == 1_000_000.0, num.hex()
    print('rate numerator 09C7C76C = 1e6')


K32 = c.WinDLL('kernel32', use_last_error=True)
K32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
K32.VirtualAlloc.restype = c.c_void_p
K32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
K32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
K32.AddVectoredExceptionHandler.restype = c.c_void_p
K32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]


def fixture():
    image = K32.VirtualAlloc(None, 0x0f000000, 0x2000, 0x04)
    assert image
    committed = set()

    def emit(rva, data, prot=0x40):
        page = rva & ~0xfff
        end = (rva + len(data) + 0xfff) & ~0xfff
        for p in range(page, end, 0x1000):
            if p not in committed:
                assert K32.VirtualAlloc(image + p, 0x1000, 0x1000, 0x40)
                committed.add(p)
        c.memmove(image + rva, bytes(data), len(data))

    def q(rva):
        return c.c_uint64.from_address(image + rva).value

    # Mock exports: record rdi/rsi/rdx/rcx at REC, return status [REC+32];
    # reader mocks also store [REC+40] through rdx (the saved-RAX slot).
    REC, IATS, MOCKS, CODE, STUB = 0x30000, 0x31000, 0x32000, 0x40000, 0x60000
    keys = ('query', 'wait', 'empty', 'reset')
    iats = {}
    for i, key in enumerate(keys):
        mock = bytes.fromhex('48b8') + struct.pack('<Q', image + REC) + bytes.fromhex(
            '48893848897008488950104889481848')
        mock = mock[:-1]  # trailing byte belongs to the next instruction
        if key in ('query', 'wait'):
            mock += bytes.fromhex('4c8b40284c8902')  # mov r8,[rax+40]; mov [rdx],r8
        mock += bytes.fromhex('8b4020c3')  # mov eax,[rax+32]; ret
        emit(MOCKS + 0x100 * i, mock)
        emit(IATS + 8 * i, struct.pack('<Q', image + MOCKS + 0x100 * i), 0x04)
        iats[key] = IATS + 8 * i

    def status(value, out=0):
        emit(REC + 32, struct.pack('<IIQ', value, 0, out), 0x04)

    def rec(i):
        return q(REC + 8 * i)

    deadend = STUB
    emit(deadend, bytes.fromhex('b8adde0000c3'))  # mov eax,0xdead; ret
    traps, hits = set(), []

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def handle(info):
        code = c.c_uint32.from_address(info[0]).value
        rip = c.c_uint64.from_address(info[1] + 0xF8)
        if code != 0xc000001d or rip.value not in traps:
            return 0
        hits.append(rip.value)
        rip.value = image + deadend
        return -1

    cursor = [CODE]

    def place(code):
        rva = cursor[0]
        emit(rva, code)
        cursor[0] = (rva + len(code) + 0xff) & ~0xff
        traps.add(image + rva + len(code) - 2)
        assert code.endswith(b'\x0f\x0b')
        return rva

    def call(entry_code, *args):
        rva = cursor[0]
        emit(rva, entry_code)
        cursor[0] = (rva + len(entry_code) + 0xff) & ~0xff
        f = c.WINFUNCTYPE(c.c_uint64, *[c.c_uint64] * len(args))(image + rva)
        return f(*args)

    cookie = K32.AddVectoredExceptionHandler(1, handle)
    assert cookie
    try:
        # -- readers: push rdi/rsi; rdi=rcx; call thunk; restore.
        for window in READERS:
            elf, _, key = window
            rva = place(emit_reader(cursor[0], window, iats))
            emit(_pe(elf) + 6, bytes.fromhex('b85151000041' '5f5dc3'))  # stock body stub
            enter = bytes.fromhex('57564889cf4883ec08e8') + struct.pack('<i', 0)
            def run(stamp, rva=rva):
                code = bytearray(enter)
                base = cursor[0]
                struct.pack_into('<i', code, len(code) - 4, rva - (base + len(code)))
                code += bytes.fromhex('4883c4085e5fc3')
                return call(bytes(code), stamp)
            status(0)
            assert run(0x0400000000000001) == 0x5151, key
            assert rec(1) == 0x0400000000000001 and rec(0) == image, key
            status(1, 0x1234)
            assert run(7) == 0x1234, key
            status(2)
            n = len(hits)
            assert run(7) == 0xdead and len(hits) == n + 1, key
        print('x64 readers: stock prologue replay, native result through saved RAX, UD2')

        # -- producers: emulate the frame (rbp locals, r13/r14/rbx).
        label = 0x0000_7000_0000_0000
        emit(_pe(0x0E3BF118), struct.pack('<Q', label), 0x04)
        tramp = bytes.fromhex('55534154415541564157575648' '89cd4c8b69084c8b7110488b5918'
                              '4883ec08ffd24883c4085e5f415f415e415d415c5b5dc3')
        for window in PRODUCERS:
            elf, original, relocate, setup, empty = window
            rva = place(emit_producer(cursor[0], window, iats))
            frame = 0x50000 + 0x800
            lane_off, counter_src, dwords_reg, dwords_off = {
                0x08524E17: (-0x50, 'r13', 'r14', -0x60),
                0x08BC0F85: (-0x70, -0x98, 'r13', -0xB8),
                0x000A876B: (-0x198, -0x208, 'r14', -0x1F8),
            }[elf]
            regs = {'r13': 0, 'r14': 0}
            obj = 0x58000
            emit(obj, bytes(0x100), 0x04)
            emit(frame - 0x400, bytes(0x500), 0x04)

            def setup_frame(lane, counter, packet_dwords, nop_dwords):
                emit(frame + lane_off, struct.pack('<Q', lane), 0x04)
                if counter_src == 'r13':
                    regs['r13'] = counter
                else:
                    emit(frame + counter_src, struct.pack('<Q', counter), 0x04)
                regs[dwords_reg] = nop_dwords
                emit(frame + dwords_off, struct.pack('<Q', packet_dwords), 0x04)
                emit(frame + 8, struct.pack('<QQQ', regs['r13'], regs['r14'], image + obj), 0x04)

            emit(_pe(empty), bytes.fromhex('b8eeee0000c3'))
            resume = _pe(elf) + len(bytes.fromhex(original))
            emit(resume, bytes.fromhex('4889f0c3'))  # observe relocated RSI
            for packet, nop, expect_empty in ((0, 0, True), (5, 0, False), (0, 2, False)):
                setup_frame(3, 9, packet, nop)
                status(1 if expect_empty else 2)
                n = len(hits)
                got = call(tramp, image + frame, image + rva)
                assert (rec(1), rec(2), rec(3) & 0xffffffff) == (3, 9, packet + nop), (hex(elf), rec(1), rec(2), rec(3))
                if expect_empty:
                    assert got == 0xeeee and len(hits) == n, hex(elf)
                else:
                    assert got == 0xdead and len(hits) == n + 1, hex(elf)
            status(0)
            setup_frame(5, 9, 0, 0)
            assert call(tramp, image + frame, image + rva) == label + (5 << 5), hex(elf)
        print('x64 producers: lane/counter/dword capture, empty rejoin, nonempty UD2,'
              ' stock replay with relocated E3BF118 load')

        # -- reset decision.
        rva = place(emit_reset(cursor[0], iats))
        emit(_pe(0x0E7BBB68), struct.pack('<Q', 0xabcdef), 0x04)
        emit(_pe(RESET[0]) + 7, bytes.fromhex('c3'))  # stock: observe replayed RAX
        emit(_pe(RESET[3]), bytes.fromhex('b836330000c3'))
        simple = bytes.fromhex('4883ec08ffd14883c408c3')
        status(0)
        assert call(simple, image + rva) == 0xabcdef
        status(1)
        assert call(simple, image + rva) == 0x3336
        status(2)
        n = len(hits)
        assert call(simple, image + rva) == 0xdead and len(hits) == n + 1
        print('x64 reset: stock replay of the alternate-array load, camera-tail rejoin, UD2')
    finally:
        K32.RemoveVectoredExceptionHandler(cookie)
        K32.VirtualFree(image, 0, 0x8000)


def attach():
    source = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    source, n1 = re.subn(
        r'(from installers.prim.attach_ps5_prim_agcdirect import [^\n]+\n)',
        r'\1from attach_ps5_frame_completion import EXPORTS as FRAME_COMPLETION, install_frame_completion\n',
        source, count=1)
    source, n2 = re.subn(r'(\+ ROW180_GPU_SCRATCH \+ DEFAULT_READERS)', r'\1 + FRAME_COMPLETION', source, count=1)
    source, n3 = re.subn(
        r'(\n(\s+)install_prim_agcdirect\(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions\)\n)',
        r'\1\2install_frame_completion(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n',
        source, count=1)
    assert (n1, n2, n3) == (1, 1, 1), (n1, n2, n3)
    scratch = Path(tempfile.mkdtemp(prefix='frame-completion-', dir=ROOT / 'target'))
    script = scratch / 'attach_scratch.py'
    script.write_text(source, encoding='utf-8')
    out = scratch / 'retail.exe'
    env_path = str(HERE)
    result = subprocess.run([sys.executable, str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(out)],
                            cwd=HERE, capture_output=True, text=True,
                            env={**__import__('os').environ, 'PYTHONPATH': env_path})
    print(result.stdout[-1500:], result.stderr[-3000:])
    assert result.returncode == 0, result.returncode
    for elf, original in WINDOWS:
        (patched,) = observations(out, False, [(elf, 1)])
        assert patched == b'\xe9', (hex(elf), patched)
    print('full attach ok:', out)


if __name__ == '__main__':
    preflight()
    fixture()
    if '--attach' in sys.argv:
        attach()
