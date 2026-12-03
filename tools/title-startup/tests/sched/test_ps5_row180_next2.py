"""Byte-check and exercise the row 180 next2 semantic-id fallback.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_next2.py [--attach] [--cargo]

* preflight: entry window and anchors identical in the ELF, the baseline PE and
  the round-4 PE (which leaves ``0299ADE0`` untouched); damaged bytes are
  rejected atomically (nothing appended, no patch).
* proof: Capstone shows ``0299ADE0`` is a call-free leaf over the table
  ``0E3A6AF8`` that returns ``0`` on a miss, and that the only writers of that
  table family (``RegisterClassedFxdbSemanticTable`` callers) are inside the
  stock effect build / mounted database loader, i.e. skipped by native
  declarations. The keyed return-word tables are re-derived from the ELF.
* x64 fixture: the emitted thunk runs against the real ``0299ADE0`` bytes and a
  synthetic semantic table. Stock hits never reach the bridge; misses reach it
  with ``(image, hash, class, guest return word)`` and its answer replaces the
  ``0``; callee-saved registers survive.
* --attach: scratch copy of ``attach_ps5_arena.py`` with the installer added.
* --cargo: unit tests of the Rust module in a scratch copy of ``arena-host``.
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

import capstone
from capstone import x86_const as X

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_next2 import ANCHORS, ENTRY, EXPORTS, RESUME, install_row180_next2
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-row180-next2'
SRC = ROOT / 'crates/skylinevice-arena-host/src/sched/startup_row180_next2.rs'
KEYED = ROOT / 'crates/skylinevice-arena-host/src/prim/startup_prim_keyedtarget.rs'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
IMAGES = [('_decomp/ps5-retail/eboot.elf', True),
          ('target/ps5-boot-current/retail.exe', False),
          ('target/wk-integ-r4/retail.exe', False)]
ALL = (ENTRY, *ANCHORS)
TABLE = 0x0E3A6AF8       # FxdbSemanticPrimaryClassTables
LEAF_SIZE = 388          # 0299ADE0..0299AF63 (IDA function bounds)
REGISTRARS = (0x0851F805, 0x0851F825, 0x08513216, 0x08548274)
REGISTER = 0x00FA3B80

KEYED_TEXTURE = (0x0386AE1C, 0x0386AEAD, 0x0386AF11, 0x0386AF75, 0x0386AFD5, 0x0386B05D,
                 0x0386B108, 0x0386B16C, 0x06326E95)
KEYED_BUFFER = (0x063F01D7,)


def _elf(va, n):
    return observations(ELF, True, [(va, n)])[0]


def _install(read, scene, patches):
    install_row180_next2(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p), read)


def preflight():
    expected = {va: bytes.fromhex(h) for va, h in ALL}
    for path, is_elf in IMAGES:
        full = ROOT / path
        assert full.is_file(), path
        got = dict(zip(expected, observations(full, is_elf, [(va, len(b)) for va, b in expected.items()]),
                       strict=True))
        assert got == expected, (path, [hex(v) for v in expected if got[v] != expected[v]])
        whole = observations(full, is_elf, [(ENTRY[0], LEAF_SIZE)])[0]
        assert whole == _elf(ENTRY[0], LEAF_SIZE), path
        if not is_elf:
            scene, patches = bytearray(), []
            _install(lambda rva, n: got[rva - 0x10000][:n], scene, patches)
            assert len(patches) == 1 and patches[0][0] == _pe(ENTRY[0]) and patches[0][3] == b'\xe9'
            print(f'{path}: entry window + {len(ANCHORS)} anchors identical, whole leaf (388 B) untouched; '
                  f'{len(scene)} thunk bytes')
        else:
            print(f'{path}: entry window + {len(ANCHORS)} anchors')
    for bad, original in expected.items():
        for byte in {0, len(original) - 1}:
            damaged = bytearray(original)
            damaged[byte] ^= 1
            data = {**expected, bad: bytes(damaged)}
            scene, patches = bytearray(), []
            try:
                _install(lambda rva, n: data[rva - 0x10000][:n], scene, patches)
            except ValueError:
                assert not scene and not patches
            else:
                raise AssertionError(f'accepted damaged byte at {bad:#x}+{byte}')
    print(f'{2 * len(expected)} damaged edge bytes all rejected atomically')


def proof():
    md = capstone.Cs(capstone.CS_ARCH_X86, capstone.CS_MODE_64)
    md.detail = True
    body = _elf(ENTRY[0], LEAF_SIZE)
    insns = list(md.disasm(body, ENTRY[0]))
    assert not [i for i in insns if i.mnemonic == 'call'], 'not a leaf'
    rips = {i.address + i.size + o.mem.disp for i in insns for o in i.operands
            if o.type == X.X86_OP_MEM and o.mem.base == X.X86_REG_RIP}
    # Primary table (0299ADEC) then, on a primary miss, the secondary table (0299AEAB).
    assert rips == {TABLE, TABLE + 0x40}, [hex(r) for r in rips]
    assert not [i for i in insns if i.mnemonic == 'jmp' and i.operands[0].type == X.X86_OP_IMM
                and not ENTRY[0] <= i.operands[0].imm < ENTRY[0] + LEAF_SIZE], 'tail jump out of the leaf'
    # The stock miss exit is `xor eax,eax` (0299AEA5) and the hit exit is `movzx eax, word [..+4]`.
    assert any(i.address == 0x0299AEA5 and i.mnemonic == 'xor' for i in insns)
    assert any(i.address == 0x0299AE99 and i.mnemonic == 'movzx' for i in insns)
    # Writers of the table family live in the stock effect build / database loader.
    for site in REGISTRARS:
        raw = _elf(site, 5)
        assert raw[0] == 0xE8 and site + 5 + struct.unpack_from('<i', raw, 1)[0] == REGISTER, hex(site)
    print('retail proof: 0299ADE0 is a call-free leaf over 0E3A6AF8 (+ secondary 0E3A6B38); RegisterClassedFxdbSemanticTable '
          'callers 0851F805/0851F825/08513216/08548274 are the only registrations seen')

    def table(name):
        text = KEYED.read_text(encoding='utf-8')
        m = re.search(r'const %s: &\[u32\] = &\[(.*?)\];' % name, text, re.S)
        return {int(x.replace('_', ''), 16) for x in re.findall(r'0x([0-9a-fA-F_]+)', m.group(1))}
    tex, buf = table('TEXTURE_RETURNS'), table('BUFFER_RETURNS')
    for sites, target, taken in ((KEYED_TEXTURE, 0x0386A690, tex), (KEYED_BUFFER, 0x0386BC10, buf)):
        for site in sites:
            raw = _elf(site, 5)
            assert raw[0] == 0xE8 and site + 5 + struct.unpack_from('<i', raw, 1)[0] == target, hex(site)
            assert site + 5 not in taken, f'{site:#x} already admitted'
            for path, is_elf in IMAGES[1:]:
                assert observations(ROOT / path, False, [(site, 5)])[0] == raw, (path, hex(site))
    print(f'keyed extras: {len(KEYED_TEXTURE)} texture + {len(KEYED_BUFFER)} buffer direct calls, '
          'unpatched in both PEs and absent from the keyed owner tables')


def rust_table():
    text = SRC.read_text(encoding='utf-8')

    def parse(name):
        m = re.search(r'const %s: &\[u32\] = &\[(.*?)\];' % name, text, re.S)
        return [int(x.replace('_', ''), 16) for x in re.findall(r'0x([0-9a-fA-F_]+)', m.group(1))]
    assert parse('KEYED_TEXTURE_EXTRA') == sorted(s + 5 for s in KEYED_TEXTURE)
    assert parse('KEYED_BUFFER_EXTRA') == sorted(s + 5 for s in KEYED_BUFFER)
    print('Rust keyed tables equal the ELF-derived return words')


def _mix(h):
    m = 0xFFFFFFFF
    d = ((h >> 16) ^ h) & m
    d = (d * 0x85EBCA6B) & m
    r = d
    r = ((r >> 13) ^ d) & m
    r = (r * 0xC2B2AE35) & m
    return (((r >> 16) ^ r) & m)


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 0x04)
    assert image

    def emit(rva, data, prot=0x40):
        start = rva & ~0xFFF
        assert k32.VirtualAlloc(image + start, ((rva + len(data) + 0xFFF) & ~0xFFF) - start, 0x1000, prot)
        c.memmove(image + rva, bytes(data), len(data))

    scene_rva, iat_rva, mock_rva, cell_rva, flag_rva, wrap_rva, ent_rva = (
        0x0EE00000, 0x0EE10000, 0x0EE20000, 0x0EE30000, 0x0EE31000, 0x0EE40000, 0x0EE50000)
    iat = {EXPORTS[0]: iat_rva}
    scene, patches = bytearray(), []
    installed = {va: bytes.fromhex(h) for va, h in ALL}
    install_row180_next2(scene, scene_rva, lambda name: iat[name], lambda *p: patches.append(p),
                         lambda rva, n: installed[rva - 0x10000][:n])
    assert len(patches) == 1
    emit(scene_rva, scene)
    emit(iat_rva, struct.pack('<Q', image + mock_rva), 0x04)
    emit(cell_rva, b'\0' * 64, 0x04)
    emit(flag_rva, b'\0' * 64, 0x04)
    # Mock bridge: record (rdi, rsi, rdx, rcx) at the cell and return [cell + 32].
    mock = (b'\x48\xb8' + struct.pack('<Q', image + cell_rva)
            + bytes.fromhex('4889384889700848895010488948184 88b4020c3'.replace(' ', '')))
    emit(mock_rva, mock)
    # Real stock leaf, then the checked JMP over its first window.
    leaf = _elf(ENTRY[0], LEAF_SIZE)
    emit(_pe(ENTRY[0]), leaf)
    site, original, address, opcode = patches[0]
    assert site == _pe(ENTRY[0]) and opcode == b'\xe9'
    emit(site, opcode + struct.pack('<i', address - site - 5) + b'\x90' * (len(bytes.fromhex(original)) - 5))
    # Secondary table (0E3A6B38): empty, so a primary miss ends in the stock `xor eax,eax`.
    emit(_pe(TABLE) + 0x40, b'\0' * 0x80, 0x04)
    # Synthetic primary table: four classes, capacity 8 each, one registered hash per class.
    stock_ids = {}
    entries_rva = 0x0F000000 - 0x100000
    for klass in range(4):
        cap = 8
        ptr = entries_rva + klass * 0x100
        entries = bytearray(cap * 8)
        h = 0x1000_0000 + klass * 0x111
        slot = _mix(h) & (cap - 1)
        struct.pack_into('<IH', entries, slot * 8, h, 0x0A00 + klass)
        emit(ptr, entries, 0x04)
        emit(_pe(TABLE) + klass * 16, struct.pack('<IIQ', cap, 0, image + ptr), 0x04)
        stock_ids[klass] = (h, 0x0A00 + klass)

    # Win64 wrapper (hash=ecx, class=edx): sentinel callee-saved registers, SysV call of the hooked leaf.
    sentinels = [0x1111111122222222, 0x3333333344444444, 0x5555555566666666, 0x7777777788888888,
                 0x99999999AAAAAAAA]
    w = bytearray()
    w += bytes.fromhex('5355575641544155' '4156' '4157'.replace(' ', ''))  # push rbx rbp rdi rsi r12..r15
    w += bytes.fromhex('4883ec08')
    for movabs, value in zip(('48bb', '49bc', '49bd', '49be', '49bf'), sentinels):
        w += bytes.fromhex(movabs) + struct.pack('<Q', value)
    w += bytes.fromhex('89cf' '89d6')                                   # edi=ecx ; esi=edx
    call_at = len(w)
    w += b'\xe8\0\0\0\0'
    return_word = wrap_rva + len(w)
    w[call_at + 1:call_at + 5] = struct.pack('<i', _pe(ENTRY[0]) - (wrap_rva + call_at + 5))
    w += bytes.fromhex('4989c2' '4531db')                                # r10=rax ; r11d=0
    for xor, value in zip(('4831d9', '4c31e1', '4c31e9', '4c31f1', '4c31f9'), sentinels):
        w += bytes.fromhex('48b9') + struct.pack('<Q', value) + bytes.fromhex(xor) + bytes.fromhex('4909cb')
    w += bytes.fromhex('4c89d0') + bytes.fromhex('48b9') + struct.pack('<Q', image + flag_rva) + bytes.fromhex('4c8919')
    w += bytes.fromhex('4883c408' '415f415e415d415c5e5f5d5b' 'c3'.replace(' ', ''))
    emit(wrap_rva, w)
    run = c.WINFUNCTYPE(c.c_uint64, c.c_uint32, c.c_uint32)(image + wrap_rva)

    def cell(index):
        return c.c_uint64.from_address(image + cell_rva + 8 * index).value

    def set_answer(value):
        for index in range(4):
            c.c_uint64.from_address(image + cell_rva + 8 * index).value = 0xDEAD
        c.c_uint64.from_address(image + cell_rva + 32).value = value

    try:
        for klass, (h, stock_id) in stock_ids.items():
            set_answer(0x7777)
            assert run(h, klass) == stock_id, (klass, hex(h))
            assert cell(0) == 0xDEAD, 'stock hit must not reach the bridge'
            assert c.c_uint64.from_address(image + flag_rva).value == 0, 'callee-saved register changed'
        miss = 0x2222_0000
        for klass in range(4):
            set_answer(0x1234)
            assert run(miss + klass, klass) == 0x1234
            assert (cell(0), cell(1), cell(2), cell(3)) == (image, miss + klass, klass, image + return_word), klass
            assert c.c_uint64.from_address(image + flag_rva).value == 0
        set_answer(0)
        assert run(miss, 0) == 0 and cell(1) == miss
        set_answer(0xFFFF)
        assert run(miss, 1) == 0xFFFF
        # hash 0 and a class with an empty table take the stock early-out; the bridge decides (Rust refuses hash 0).
        set_answer(0)
        assert run(0, 0) == 0
        assert run(miss, 7) == 0 and (cell(1), cell(2)) == (miss, 7)
        # A hit that happens to alias a missing hash in another class never reaches the bridge.
        set_answer(0x4444)
        assert run(stock_ids[2][0], 2) == stock_ids[2][1]
        assert cell(0) == 0xDEAD
    finally:
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: stock hits return the stock id without the bridge; misses reach (image, hash, class, return word) '
          'and take its answer (0 keeps the miss); RBX/RBP/R12-R15 preserved; real 0299ADE0 bytes executed')


def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)

    at = 'from installers.sched.attach_ps5_row180_next import EXPORTS as ROW180_NEXT, install_row180_next'
    if at not in source:
        at = 'from installers.sched.attach_ps5_row180_tailA import EXPORTS as ROW180_TAIL_A, install_row180_tail_a'
    replace_one(at, at + '\nfrom attach_ps5_row180_next2 import EXPORTS as ROW180_NEXT2, install_row180_next2')
    if '+ ROW180_NEXT' in source:
        replace_one('+ ROW180_NEXT', '+ ROW180_NEXT + ROW180_NEXT2')
    else:
        replace_one('+ ROW180_TAIL_A + ROW180_C26 + ROW180_C09',
                    '+ ROW180_TAIL_A + ROW180_C26 + ROW180_C09 + ROW180_NEXT2')
    at = '    install_row180_next(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    if at not in source:
        at = '    install_row180_tail_a(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    replace_one(at, at + '\n    install_row180_next2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    script = OUT / 'attach_ps5_arena_next2.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT / 'retail.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(staged)],
                   cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')})
    assert staged.is_file()
    (data,) = observations(staged, False, [(ENTRY[0], 6)])
    assert data[0] == 0xE9 and data[5] == 0x90, data.hex()
    (rest,) = observations(staged, False, [(RESUME, 6)])
    assert rest == bytes.fromhex('0f84b9000000'), rest.hex()
    print('full integrated scratch attach: exit 0, entry JMP read back from the staged PE; EXPORTS =',
          [e.decode() for e in EXPORTS])


def cargo_tests():
    work = OUT / 'arena-host'
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(ROOT / 'crates/skylinevice-arena-host', work, ignore=shutil.ignore_patterns('target'))
    out = work / 'src/startup_output.rs'
    text = out.read_text(encoding='utf-8').replace('\r\n', '\n')
    module = '#[path = "sched/startup_row180_next2.rs"]\npub(crate) mod startup_row180_next2;'
    anchor = '#[path = "sched/startup_row180_next.rs"]\npub(crate) mod startup_row180_next;'
    assert anchor in text, 'row180_next anchor missing in startup_output.rs'
    if module not in text:
        out.write_text(text.replace(anchor, anchor + '\n' + module, 1), encoding='utf-8')
    manifest = (work / 'Cargo.toml').read_text(encoding='utf-8')
    manifest = re.sub(r'path\s*=\s*"(\.\./[^"]*)"',
                      lambda m: 'path = "' + (ROOT / 'crates/skylinevice-arena-host' / m.group(1)).resolve().as_posix() + '"',
                      manifest)
    (work / 'Cargo.toml').write_text(manifest, encoding='utf-8')
    if (ROOT / 'Cargo.lock').exists():
        shutil.copy(ROOT / 'Cargo.lock', work / 'Cargo.lock')
    subprocess.run(['cargo', 'test', '--locked', '--release', '--manifest-path', str(work / 'Cargo.toml'),
                    '--target-dir', str(OUT), '--lib', 'startup_row180_next2'], check=True,
                   env={**os.environ, 'CARGO_BUILD_JOBS': '2', 'CMAKE_BUILD_PARALLEL_LEVEL': '1'})


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    p.add_argument('--cargo', action='store_true')
    args = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    proof()
    rust_table()
    fixture()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
