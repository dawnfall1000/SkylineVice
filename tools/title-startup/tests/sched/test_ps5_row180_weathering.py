"""Check weathering against retail ELF/PE; run generated x64 without booting."""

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
import ctypes as c
import hashlib
import os
import struct
import subprocess

from capstone import Cs, CS_ARCH_X86, CS_MODE_64, CS_OP_IMM, CS_OP_MEM, CS_OP_REG
from capstone.x86_const import X86_REG_RIP, X86_REG_EDI, X86_REG_ESI, X86_REG_AX
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations
from installers.sched.attach_ps5_row180_weathering import (
    DECLARE, SECOND, BUFFER, RECIPE, CALLS, EXPORTS, WINDOWS, ANCHORS,
    install_row180_weathering, _pe,
)

ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
BODY = (0x252F350, 0x252FC29)


def stock_windows(path, is_elf):
    expected = (*WINDOWS, *ANCHORS)
    observed = observations(path, is_elf, [(a, len(bytes.fromhex(b))) for a, b in expected])
    assert observed == [bytes.fromhex(b) for _, b in expected], path
    lo, hi = BODY
    return dict(zip((_pe(a) for a, _ in expected), observed)), observations(path, is_elf, [(lo, hi - lo)])[0]


def install(data, body, scene_rva, iat):
    scene, patches = bytearray(), []
    def read(rva, n):
        if rva == _pe(BODY[0]) and n == len(body):
            return body
        return data[rva][:n]
    install_row180_weathering(scene, scene_rva, iat, lambda *p: patches.append(p), read)
    return scene, patches


def proof(body):
    md = Cs(CS_ARCH_X86, CS_MODE_64)
    md.detail = True
    pending = None
    result, other = [], []
    for i in md.disasm(body, BODY[0]):
        op = i.operands
        if len(op) == 2 and op[0].type == CS_OP_REG:
            if op[0].reg == X86_REG_EDI and i.mnemonic == 'mov' and op[1].type == CS_OP_IMM:
                name_hash = op[1].imm
            if op[0].reg == X86_REG_ESI:
                if i.mnemonic == 'xor':
                    semantic_class = 0
                elif i.mnemonic == 'mov' and op[1].type == CS_OP_IMM:
                    semantic_class = op[1].imm
        if i.mnemonic == 'call' and op[0].type == CS_OP_IMM:
            if op[0].imm == 0x299ADE0:
                assert pending is None
                pending = (i.address, semantic_class, name_hash)
            elif op[0].imm in (0x252FC30, 0x38680F0):
                other.append(i.address)
        if (pending and i.mnemonic == 'mov' and op[0].type == CS_OP_MEM
                and op[0].mem.base == X86_REG_RIP and op[1].type == CS_OP_REG and op[1].reg == X86_REG_AX):
            result.append((*pending, i.address + i.size + op[0].mem.disp))
            pending = None
    assert pending is None and tuple(x[0] for x in result) == CALLS
    assert len(result) == len({x[3] for x in result}) == 42
    assert len(other) == 9
    source = (ROOT / 'crates/skylinevice-arena-host/src/sched/startup_row180_weathering.rs').read_text()
    import re
    table = source.split('const SEMANTICS:', 1)[1].split('];', 1)[0]
    rust = [(int(k), int(h.replace('_', ''), 16)) for k, h in re.findall(r'\(([013]), 0x([\da-f_]+)\)', table)]
    assert rust == [r[1:3] for r in result]
    print('ELF: 42 ordered classed semantic calls/stores match the Rust table; 9 separate pointer lookups')


def preflight():
    data, body = stock_windows(ELF, True)
    for path in (BASELINE, ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'):
        assert stock_windows(path, False) == (data, body), path
    scene, patches = install(data, body, 0x10000000, lambda _: 0x10010000)
    assert len(patches) == len(WINDOWS)
    for a, b in data.items():
        for k in {0, len(b) - 1}:
            changed = b[:k] + bytes([b[k] ^ 1]) + b[k+1:]
            try:
                install({**data, a: changed}, body, 0x10000000, lambda _: 0x10010000)
            except ValueError:
                pass
            else:
                raise AssertionError(f'accepted mismatch at PE {a + k:x}')
    damaged = body[:0x95] + bytes([body[0x95] ^ 1]) + body[0x96:]
    try:
        install(data, damaged, 0x10000000, lambda _: 0x10010000)
    except ValueError:
        pass
    else:
        raise AssertionError('accepted changed stock function body')
    print(f'preflight: {len(patches)} windows, full function body and mutation checks; {len(scene)} thunk bytes')
    proof(body)
    return data, body


def fixture(data, body):
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    image = k32.VirtualAlloc(None, 0x0C100000, 0x2000, 4)
    assert image
    scene_rva, iat, mock, state, lane, entry = (0x0C000000 + i * 0x10000 for i in range(6))
    parent = image + _pe(0x064D68C2)
    name = image + _pe(0x09C59639)
    snap, saved = state + 0x100, state + 0x200

    def emit(at, blob, prot=0x40):
        assert k32.VirtualAlloc(image + at, len(blob), 0x1000, prot)
        c.memmove(image + at, blob, len(blob))

    def q(at):
        return c.c_uint64.from_address(image + at)

    def b(va):
        return c.c_uint8.from_address(image + _pe(va)).value

    def u16(va):
        return c.c_uint16.from_address(image + _pe(va)).value

    def rel(op, at, to):
        return op + struct.pack('<i', to - at - 5)

    def absolute(op, va):
        return bytes.fromhex(op) + struct.pack('<Q', va)

    def invoke(va, initial=0x11226677):
        # Save Win64 nonvolatiles used by the guest. The synthetic cut sees
        # SysV pre-call (16-byte aligned) RSP and the same return slot layout.
        prefix = (bytes.fromhex('535657554156415748bb') + struct.pack('<Q', image + lane)
                  + absolute('48bd', image + lane + 0x100)
                  + absolute('48bf', name) + absolute('48be', 0x1234567890)
                  + b'\xb8' + struct.pack('<I', initial))
        emit(entry, prefix + rel(b'\xe8', entry + len(prefix), _pe(va)) + bytes.fromhex('415f415e5d5f5e5bc3'))
        return c.WINFUNCTYPE(c.c_uint64)(image + entry)()

    ids = [0x801 + i * 13 for i in range(len(CALLS))]
    scene, patches = install(data, body, scene_rva, lambda sym: iat + 8 * EXPORTS.index(sym))
    emit(scene_rva, bytes(scene))
    emit(iat, struct.pack('<QQ', image + mock, image + mock + 0x100), 4)
    emit(state, bytes(0x300), 4)
    emit(snap, struct.pack('<4B42H', 0x13, 0x26, 0x39, 0xff, *ids), 4)
    emit(lane, bytes(0x110), 4)
    q(lane + 0x108).value = parent
    emit(_pe(0x0252F350), body)
    for rva, original, target, opcode in patches:
        raw = bytes.fromhex(original)
        emit(rva, rel(opcode, rva, target).ljust(len(raw), b'\x90'))
        emit(rva + len(raw), b'\xc3')  # inspect only the immediate continuation result
    emit(_pe(SECOND[0]) + 7, bytes.fromhex('4889c8c3'))
    # Replay the genuine DL publication at each native selector rejoin.
    for lo, hi in ((0x252F3DC, 0x252F3E9), (0x252F894, 0x252F8A1)):
        emit(_pe(lo), body[lo - BODY[0]:hi - BODY[0]] + b'\xc3')
    emit(_pe(0x0B3F4EB8), bytes(0x10), 4)
    emit(_pe(0x0B3F54B8), bytes(2), 4)
    emit(_pe(0x0B3F55DC), bytes(2), 4)
    # Preparation observes all four args and returns the fixture snapshot or null.
    emit(mock, absolute('48b8', image + state) + bytes.fromhex(
        '488938488970084889501048894818488b4020c3'))
    emit(mock + 0x100, absolute('48b8', image + state) + bytes.fromhex('4889782848ff4030c3'))
    stock = absolute('49bb', image + saved) + bytes.fromhex('49893b49897308488b042449894310c3')
    for va in (0x03948FC0, 0x0299ADE0, 0x02C1F370):
        emit(_pe(va), stock)
    targets = [p[2] for p in patches]
    guards = {image + targets[i+1] - 2 for i in (2, 3)}
    seen = []
    emit(entry + 0x200, bytes.fromhex('b8dec00000c3'))

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def handler(info):
        rip = c.c_uint64.from_address(info[1] + 0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xC000001D or rip.value not in guards:
            return 0
        seen.append(rip.value)
        rip.value = image + entry + 0x200
        return -1

    cookie = k32.AddVectoredExceptionHandler(1, handler)
    assert cookie
    try:
        assert invoke(DECLARE[0]) == image + _pe(DECLARE[0]) + 5
        assert [q(saved + i).value for i in (0, 8, 16)] == [name, 0x1234567890, image + _pe(DECLARE[0]) + 5]
        assert not q(lane + 0x70).value and (b(0x0B3F4EC0), b(0x0B3F4EC1)) == (0, 0)
        for va in CALLS:
            assert invoke(va) == image + _pe(va) + 5
        assert invoke(BUFFER[0]) == image + _pe(BUFFER[0]) + 5
        assert invoke(RECIPE[0]) == 0 and invoke(SECOND[0]) == 0
        assert not seen
        q(state + 0x20).value = image + snap
        invoke(DECLARE[0])
        assert [q(state + i).value for i in (0, 8, 16, 24)] == [image, name, 0x1234567890, parent]
        assert (b(0x0B3F4EC0), b(0x0B3F4EC1)) == (0x13, 0x26)
        assert q(_pe(0x0B3F4EB8)).value == 0
        invoke(SECOND[0])
        assert (b(0x0B3F54B8), b(0x0B3F54B9), u16(0x0B3F55DC)) == (0x39, 0xff, 0x6677)
        for va, expected in zip(CALLS, ids, strict=True):
            assert invoke(va) == expected, hex(va)
        assert not q(lane + 0x70).value and q(state + 0x28).value == image + snap
        assert q(state + 0x30).value == 1
        for va, exact_trap in zip((BUFFER[0], RECIPE[0]), (image + targets[3] - 2, image + targets[4] - 2)):
            invoke(DECLARE[0])
            assert invoke(va) == 0xc0de and seen[-1] == exact_trap
            assert not q(lane + 0x70).value
        assert len(seen) == 2 and q(state + 0x30).value == 3
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: 42 native IDs and stock returns, four selector writes, two exact frontiers and release')


def scratch_attach():
    tools = ROOT / 'tools/title-startup'
    out = ROOT / 'target/wk-weathering'
    out.mkdir(exist_ok=True)
    text = (tools / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    text = text.replace('from installers.sched.attach_ps5_row180_tailB import',
        'from installers.sched.attach_ps5_row180_weathering import EXPORTS as ROW180_WEATHERING, install_row180_weathering\n'
        'from installers.sched.attach_ps5_row180_tailB import', 1)
    text = text.replace('+ ROW180_TAILB +', '+ ROW180_TAILB + ROW180_WEATHERING +', 1)
    hook = '    install_row180_tailB(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    assert text.count(hook) == 1
    text = text.replace(hook, hook + '\n    install_row180_weathering(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    script = out / 'attach_weathering_scratch.py'
    script.write_text(text, encoding='utf-8')
    dest = out / 'retail.exe'
    subprocess.run(['py', '-3.12', str(script), str(BASELINE), str(dest)], check=True,
                   cwd=ROOT, env={**os.environ, 'PYTHONPATH': str(tools)})
    assert all(x == b'\xe9' for x in observations(dest, False, [(a, 1) for a, _ in WINDOWS]))
    print('scratch attach: all weathering JMPs read back')


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    args = p.parse_args()
    fixture(*preflight())
    if args.attach:
        scratch_attach()
