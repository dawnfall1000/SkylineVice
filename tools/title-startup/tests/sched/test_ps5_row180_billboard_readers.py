"""Byte-check and exercise the row 180 billboard reader detours.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_billboard_readers.py [--attach] [--cargo] [--scan]

* preflight: every patch window and anchor identical in the ELF, the baseline PE
  and the integrated PEs; no overlap with the tail B windows or with each other;
  every damaged edge byte is rejected atomically.
* readers: every IDA-listed reader of 0BF20EA8 decodes to a RIP-relative load of
  the cell, and the 20 pass-lookup sites in 02523E90 / 02524220 each call the
  single choke point 02524170 within 0x15 bytes (so one entry detour covers them).
* --scan: exhaustive RIP-relative scan of the whole ELF text for 0BF20EA8 /
  0BF20EB0, compared with the expected reader set.
* x64 fixture: the emitted thunks run in-process against a mock image: the entry
  fast path, native `ret`, bind skip, stock replay, call skip and the focused UD2.
* --attach: scratch copy of attach_ps5_arena.py with tail B and this installer
  added; the full integrated attach must succeed and the five JMPs read back.
* --cargo: unit tests of the Rust module in a scratch copy of arena-host.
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
import ctypes as c
import os
import re
import shutil
import struct
import subprocess
import sys
from pathlib import Path

import capstone

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_billboard_readers import (ANCHORS, AS_BIND, BIND, DRAW, EXPORTS, RETIRE, WARM, WINDOWS,
                                                 install_row180_billboard_readers)
from installers.sched.attach_ps5_row180_tailB import WINDOWS as TAILB_WINDOWS
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-row180-billboard-readers'
SRC = ROOT / 'crates/skylinevice-arena-host/src/sched/startup_row180_billboard_readers.rs'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
IMAGES = [('_decomp/ps5-retail/eboot.elf', True),
          ('target/ps5-boot-current/retail.exe', False),
          ('target/ps5-boot-current/retail.exe', False),
          ('target/wk-deftex/retail.exe', False),
          ('target/wk-row180-tailB/retail.exe', False)]
EFFECT_CELL, BLOCK_CELL = 0x0BF20EA8, 0x0BF20EB0

# IDA xrefs (private copy) to 0BF20EA8 outside 03507B50, and the classification.
READERS = {
    0x0134F931: ('0134EF90', 'frame job (019174A0); empty-frame native skip, non-empty trap'),
    0x063487D0 + (0x06349DF5 - 0x063487D0): ('063487D0', 'frame draw translator; trap when reached'),
    0x063F5A13: ('063F4480', 'flag-gated [0BDB7AE3]; trap when reached'),
}
PASS_LOOKUPS_23E90 = [0x02523EA1] + [0x02523EC5 + 0x21 * i for i in range(15)]
PASS_LOOKUPS_24220 = [0x0252422D + 0x21 * i for i in range(4)]
CHOKE = 0x02524170


def decode(data, va, size=15):
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    return list(md.disasm(data[va + 0x4000: va + 0x4000 + size], va))


def preflight():
    expected = {va: bytes.fromhex(h) for va, h in (*WINDOWS, *ANCHORS)}
    for path, is_elf in IMAGES:
        full = ROOT / path
        if not full.is_file():
            print(f'skip missing {path}')
            continue
        got = dict(zip(expected, observations(full, is_elf, [(va, len(b)) for va, b in expected.items()]),
                       strict=True))
        assert got == expected, (path, [hex(v) for v in expected if got[v] != expected[v]])
        scene, patches = bytearray(), []
        install_row180_billboard_readers(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p),
                                         lambda rva, n: got[rva - 0x10000][:n])
        assert len(patches) == 5
        print(f'{path}: 5 windows + {len(ANCHORS)} anchors identical; {len(scene)} thunk bytes')
    spans = sorted((va, va + len(bytes.fromhex(h))) for va, h in (*WINDOWS, *TAILB_WINDOWS))
    for (a0, a1), (b0, b1) in zip(spans, spans[1:]):
        assert a1 <= b0, ('overlapping windows', hex(a0), hex(b0))
    print(f'{len(spans)} windows (5 readers + {len(TAILB_WINDOWS)} tail B) are disjoint')
    for bad, original in expected.items():
        for byte in {0, len(original) - 1}:
            damaged = bytearray(original)
            damaged[byte] ^= 1
            data = {**expected, bad: bytes(damaged)}
            scene, patches = bytearray(), []
            try:
                install_row180_billboard_readers(scene, 0x10000000, lambda _: 0x10001000,
                                                 lambda *p: patches.append(p), lambda rva, n: data[rva - 0x10000][:n])
            except ValueError:
                assert not scene and not patches
            else:
                raise AssertionError(f'accepted damaged byte at {bad:#x}+{byte}')
    print(f'{2 * len(expected)} damaged edge bytes all rejected atomically')


def rip_target(ins):
    for op in ins.operands:
        if op.type == capstone.x86.X86_OP_MEM and op.mem.base == capstone.x86.X86_REG_RIP:
            return ins.address + ins.size + op.mem.disp
    return None


def readers():
    data = ELF.read_bytes()
    for va, (fn, why) in READERS.items():
        ins = decode(data, va)[0]
        assert ins.mnemonic == 'mov' and rip_target(ins) == EFFECT_CELL, (hex(va), ins.mnemonic, ins.op_str)
    for va in (*PASS_LOOKUPS_23E90, *PASS_LOOKUPS_24220):
        seq = decode(data, va, 0x40)
        assert rip_target(seq[0]) == EFFECT_CELL and seq[0].op_str.startswith('rdi'), hex(va)
        calls = [i for i in seq[1:12] if i.mnemonic in ('call', 'jmp') and i.op_str.startswith('0x')]
        assert calls and int(calls[0].op_str, 16) == CHOKE, (hex(va), calls and calls[0].op_str)
    # The choke prologue is exactly the 8 byte window; the null effect reaches 08541150 at 025241B4.
    window = decode(data, CHOKE, 8)
    assert sum(i.size for i in window[:4]) == 8
    print(f'{len(READERS)} frame readers decode as RIP loads of 0BF20EA8; '
          f'{len(PASS_LOOKUPS_23E90) + len(PASS_LOOKUPS_24220)} pass lookups all call 02524170')
    # tail B's own reads/writes are the declaration span 03507B50 (not readers).
    ret = decode(data, RETIRE[0], 5)[0]
    assert ret.mnemonic == 'call' and int(ret.op_str, 16) == 0x02C286B0
    ctor = decode(data, 0x084E3B40, 0x40)
    writes = {i.op_str for i in ctor if i.mnemonic == 'mov' and i.op_str.startswith(('qword ptr [rdi', 'word ptr [rdi'))}
    assert writes == {'qword ptr [rdi + 0x30], 0', 'word ptr [rdi + 0x3a], 0'}, writes
    dtor = decode(data, 0x02C286B0, 0x1d0)
    reads_28 = [i for i in dtor if i.mnemonic == 'mov' and 'rbx + 0x28]' in i.op_str]
    assert reads_28, 'destructor no longer reads [block+0x28]'
    print('0699D430 retire: ctor writes only +0x30/+0x3a, destructor reads [block+0x28] '
          f'at {reads_28[0].address:08X} -> stock destructor on the unbuilt block is unsafe; call skipped')


def scan():
    import numpy as np
    data = ELF.read_bytes()
    text = np.frombuffer(data, dtype=np.uint8, count=0x8F00000, offset=0x4000)
    found = {EFFECT_CELL: [], BLOCK_CELL: []}
    step = 1 << 24
    for base in range(0, len(text) - 12, step):
        chunk = text[base: base + step + 12]
        n = len(chunk) - 8
        disp = (chunk[0:n].astype(np.uint32) | (chunk[1:n + 1].astype(np.uint32) << 8)
                | (chunk[2:n + 2].astype(np.uint32) << 16) | (chunk[3:n + 3].astype(np.uint32) << 24)).view(np.int32)
        pos = np.arange(n, dtype=np.int64) + base
        for cell in found:
            for k in (0, 1, 2, 4):
                hit = np.nonzero(pos + 4 + k + disp == cell)[0]
                for h in hit:
                    found[cell].append((int(pos[h]) + 0, k))
    reals = {}
    for cell, items in found.items():
        out = []
        for p, k in items:
            for back in (3, 4, 2, 5, 6, 7, 8):
                ins = decode(data, p - back, 16)[:1]
                if ins and ins[0].address + ins[0].size == p + 4 + k and rip_target(ins[0]) == cell:
                    out.append(ins[0].address)
                    break
        reals[cell] = sorted(set(out))
    r1 = reals[EFFECT_CELL]
    r2 = reals[BLOCK_CELL]
    outside = [a for a in r1 if not 0x03507B50 <= a < 0x0350A3C7]
    expect = sorted(READERS) + PASS_LOOKUPS_23E90 + PASS_LOOKUPS_24220
    assert outside == sorted(expect), ([hex(x) for x in outside], len(outside), len(expect))
    assert [a for a in r2 if not 0x03507B50 <= a < 0x0350A3C7] == [0x063F66FC, 0x0699E78F, 0x0699E7B0], [hex(a) for a in r2]
    print(f'exhaustive scan: 0BF20EA8 has {len(outside)} readers outside 03507B50 (== expected set); '
          f'0BF20EB0 outside readers {[hex(a) for a in r2 if not 0x03507B50 <= a < 0x0350A3C7]}')


def next_trap(scene, offset):
    index = bytes(scene).find(b'\x0f\x0b', offset)
    assert index >= 0
    return index - offset


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, c.c_void_p]
    k32.AddVectoredExceptionHandler.restype = c.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
    image = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 0x04)
    assert image

    def emit(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image + rva, len(data), 0x1000, prot)
        c.memmove(image + rva, bytes(data), len(data))

    def jump(there, at):
        return b'\xe9' + struct.pack('<i', there - at - 5)

    scene_rva, iat_rva, mock_rva, log_rva, entry_rva, frame_rva = (0x0EE00000, 0x0EE10000, 0x0EE20000,
                                                                    0x0EE30000, 0x0EE40000, 0x0EE50000)
    iat = {b'skylinevice_row180_billboard_reader': iat_rva}
    scene, patches = bytearray(), []
    stock = {va: bytes.fromhex(h) for va, h in (*WINDOWS, *ANCHORS)}
    install_row180_billboard_readers(scene, scene_rva, lambda name: iat[name], lambda *p: patches.append(p),
                                     lambda rva, n: stock[rva - 0x10000][:n])
    assert len(patches) == 5
    emit(scene_rva, scene)
    emit(iat_rva, struct.pack('<Q', image + mock_rva), 0x04)
    for site, original, address, opcode in patches:
        emit(site, opcode + struct.pack('<i', address - site - 5) + b'\x90' * (len(bytes.fromhex(original)) - 5))
    # Mock reader: log RDI..R9 at log_rva, return the dword at log_rva+0x30.
    log = image + log_rva
    mock = (b'\x48\xb8' + struct.pack('<Q', log) + b'\x48\x89\x38\x48\x89\x70\x08\x48\x89\x50\x10'
            b'\x48\x89\x48\x18\x4c\x89\x40\x20\x4c\x89\x48\x28\x48\xff\x40\x38\x8b\x40\x30\xc3')
    emit(mock_rva, mock)
    emit(log_rva, b'\0' * 0x40, 0x04)
    status = lambda value: c.c_uint32.from_address(log + 0x30).__setattr__('value', value)
    calls = lambda: c.c_uint64.from_address(log + 0x38).value
    logged = lambda: struct.unpack('<6Q', c.string_at(log, 0x30))

    # Stock continuations and callees.
    code = bytes.fromhex('415e415f5d') + b'\xb8\x77\x00\x00\x00\xc3'
    emit(_pe(WARM[0] + 8), code)
    emit(_pe(BIND[0] + 7), b'\xc3')                                # stock rejoin 0134F938: RAX = [0BF20EA8]
    emit(_pe(0x0134FB9C), bytes.fromhex('4c89f0c3'))               # native rejoin: RAX = R14
    emit(_pe(DRAW[0] + 7), bytes.fromhex('5dc3'))                  # stock rejoin: pop rbp (fixture frame)
    emit(_pe(AS_BIND[0] + 7), b'\xc3')
    emit(_pe(0x02C286B0), bytes.fromhex('488b0424c3'))             # stock destructor: returns its return word
    emit(_pe(RETIRE[0] + 5), b'\xc3')
    cells = {EFFECT_CELL: 0x1122334455667788}
    for cell, value in cells.items():
        emit(_pe(cell), struct.pack('<Q', value), 0x04)
    emit(frame_rva, b'\0' * 0x400, 0x04)
    c.c_uint8.from_address(image + frame_rva + 0x40).value = 0x5C   # [rbp-0xC0] with rbp = frame+0x100
    # Trap landing pads: plain and with the fixture's `pop rbp`.
    trap_plain, trap_rbp = entry_rva + 0x8000, entry_rva + 0x8010
    emit(trap_plain, bytes.fromhex('b84e000000c3'))
    emit(trap_rbp, bytes.fromhex('5db84e000000c3'))

    used = [0]

    def call(site, prelude=b''):
        at = entry_rva + used[0]
        code = prelude + jump(_pe(site), at + len(prelude))
        emit(at, code)
        used[0] += len(code) + 16
        return c.WINFUNCTYPE(c.c_uint64)(image + at)()

    mov = lambda reg, value: {'rdi': b'\x48\xbf', 'rsi': b'\x48\xbe', 'rdx': b'\x48\xba', 'rcx': b'\x48\xb9',
                              'r8': b'\x49\xb8', 'r12': b'\x49\xbc', 'r14': b'\x49\xbe', 'rax': b'\x48\xb8'}[reg] + struct.pack('<Q', value)
    frame_prelude = lambda: b'\x55' + b'\x48\xbd' + struct.pack('<Q', image + frame_rva + 0x100)   # push rbp; mov rbp,imm

    trap_map, hits = {}, []
    ud2s = bytes(scene).count(b'\x0f\x0b')
    assert ud2s == len(patches), (ud2s, len(patches))
    for (site, original, address, opcode), pad in zip(patches, (trap_plain, trap_plain, trap_rbp, trap_plain, trap_plain)):
        trap_map[image + address + next_trap(scene, address - scene_rva)] = image + pad

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def handle(info):
        exception, context = info[0], info[1]
        code = c.c_uint32.from_address(exception).value
        rip = c.c_uint64.from_address(context + 0xF8)
        if code != 0xc000001d or rip.value not in trap_map:
            return 0
        hits.append(rip.value)
        rip.value = trap_map[rip.value]
        return -1

    cookie = k32.AddVectoredExceptionHandler(1, handle)
    assert cookie
    try:
        image_base = image
        # 02524170 entry. RDI != 0: fast path, the mock is never asked.
        status(1)
        before = calls()
        assert call(WARM[0], mov('rdi', 0x1000)) == 0x77 and calls() == before
        status(0)
        # RDI == 0, status 0: stock replay (prologue + rejoin).
        regs = mov('rdi', 0) + mov('rsi', 3) + mov('rdx', 4) + mov('rcx', 0xAAA0) + mov('r8', 0xBBB0)
        assert call(WARM[0], regs) == 0x77
        assert logged()[1:6] == (1, 3, 4, 0xAAA0, 0xBBB0), logged()
        assert logged()[0] == image_base and calls() == before + 1
        # status 1: native `ret` straight back to the caller; the rejoin stub (0x77) is not reached.
        status(1)
        assert call(WARM[0], regs + mov('rax', 0x5151)) == 0x5151
        assert logged()[1:6] == (1, 3, 4, 0xAAA0, 0xBBB0)
        status(2)
        assert call(WARM[0], regs) == 0x4E and len(hits) == 1
        # 0134F931: status 0 replays `mov rax,[0BF20EA8]`; 1 jumps to 0134FB9C with R14 intact; 2 traps.
        bind = mov('r12', 0x12) + mov('r14', 0)
        status(0)
        assert call(BIND[0], bind) == 0x1122334455667788
        status(1)
        assert call(BIND[0], mov('r12', 0x12) + mov('r14', 0x4D)) == 0x4D
        assert logged()[1:4] == (2, 0x12, 0x4D), logged()
        status(2)
        assert call(BIND[0], bind) == 0x4E and len(hits) == 2
        # 06349DF5: selector from [rbp-0xC0]; stock replay or trap, never a native success.
        status(0)
        assert call(DRAW[0], frame_prelude()) == 0x1122334455667788
        assert logged()[1:3] == (3, 0x5C), logged()
        for value in (1, 2):
            status(value)
            n = len(hits)
            assert call(DRAW[0], frame_prelude()) == 0x4E and len(hits) == n + 1
        # 063F5A13: same contract, no frame.
        status(0)
        assert call(AS_BIND[0]) == 0x1122334455667788 and logged()[1] == 4
        for value in (1, 2):
            status(value)
            n = len(hits)
            assert call(AS_BIND[0]) == 0x4E and len(hits) == n + 1
        # 0699E79E: status 0 -> exact stock call (return word); 1 -> call skipped; 2 -> trap.
        status(0)
        assert call(RETIRE[0]) == image_base + _pe(RETIRE[0] + 5) and logged()[1] == 5
        status(1)
        assert call(RETIRE[0], mov('rax', 0x77)) == 0x77
        status(2)
        n = len(hits)
        assert call(RETIRE[0]) == 0x4E and len(hits) == n + 1
        assert calls() >= before
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: entry fast path never asks the mock; stock replay keeps return words; native `ret`, bind skip to '
          '0134FB9C, destructor-call skip; status 1/2 at the console binds reaches the focused UD2')


def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)
    at = 'from installers.sched.attach_ps5_row180_ph_g2 import EXPORTS as ROW180_PH_G2, install_row180_ph_g2'
    replace_one(at, at + '\nfrom attach_ps5_row180_tailB import EXPORTS as ROW180_TAILB, install_row180_tailB'
                '\nfrom attach_ps5_row180_billboard_readers import EXPORTS as ROW180_BB_READERS, '
                'install_row180_billboard_readers')
    replace_one('+ ROW180_PH_G2', '+ ROW180_PH_G2 + ROW180_TAILB + ROW180_BB_READERS')
    at = '    install_row180_ph_g2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    replace_one(at, at + '\n    install_row180_tailB(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
                '\n    install_row180_billboard_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, '
                'read_instructions)')
    script = ROOT / 'tools/title-startup/_scratch_attach_billboard_readers.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT / 'retail.exe'
    staged.unlink(missing_ok=True)
    try:
        subprocess.run(['py', '-3.12', str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(staged)],
                       cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')})
    finally:
        script.unlink(missing_ok=True)
    assert staged.is_file()
    for (va, _), data in zip(WINDOWS, observations(staged, False, [(v, len(bytes.fromhex(h))) for v, h in WINDOWS])):
        assert data[0] == 0xE9 and data[5:] == b'\x90' * (len(data) - 5), hex(va)
    for (va, _), data in zip(TAILB_WINDOWS, observations(staged, False, [(v, len(bytes.fromhex(h))) for v, h in TAILB_WINDOWS])):
        assert data[0] == 0xE9, hex(va)
    print('full integrated scratch attach (tail B + readers): 5 reader JMPs and 3 tail B JMPs read back; EXPORTS =',
          [e.decode() for e in EXPORTS])


def cargo_tests():
    work = OUT / 'arena-host'
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(ROOT / 'crates/skylinevice-arena-host', work, ignore=shutil.ignore_patterns('target'))
    out = work / 'src/startup_output.rs'
    text = out.read_text(encoding='utf-8')
    anchor = '#[path = "sched/startup_row180_hair_graph.rs"]\npub(crate) mod startup_row180_hair_graph;'
    assert anchor in text
    add = ''
    if 'startup_row180_tailB' not in text:
        add += '\n#[path = "sched/startup_row180_tailB.rs"]\npub(crate) mod startup_row180_tailB;'
    add += '\n#[path = "sched/startup_row180_billboard_readers.rs"]\npub(crate) mod startup_row180_billboard_readers;'
    out.write_text(text.replace(anchor, anchor + add, 1), encoding='utf-8')
    manifest = (work / 'Cargo.toml').read_text(encoding='utf-8')
    manifest = re.sub(r'path\s*=\s*"(\.\./[^"]*)"',
                      lambda m: 'path = "' + (ROOT / 'crates/skylinevice-arena-host' / m.group(1)).resolve().as_posix() + '"',
                      manifest)
    (work / 'Cargo.toml').write_text(manifest, encoding='utf-8')
    if (ROOT / 'Cargo.lock').exists():
        shutil.copy(ROOT / 'Cargo.lock', work / 'Cargo.lock')
    target = str(OUT / 'cargo-target')
    subprocess.run(['cargo', 'test', '--locked', '--release', '--manifest-path', str(work / 'Cargo.toml'),
                    '--target-dir', target, '--lib', 'startup_row180_billboard_readers'], check=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    p.add_argument('--cargo', action='store_true')
    p.add_argument('--scan', action='store_true')
    args = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    readers()
    if args.scan:
        scan()
    fixture()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
