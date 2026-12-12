"""Byte-check and exercise the row 180 tail B billboard declaration detours.

    py -3.12 tools/title-startup/tests/sched/test_ps5_row180_tailB.py [--staged PE] [--attach] [--cargo]

* preflight: verify original ELF and baseline PE windows and anchors, then
  verify damaged edge bytes are rejected atomically.
* --staged: compare all installed jumps and thunks to the regenerated machine
  code using the staged import table and the first installed jump destination.
* selector table: the Rust SELECTORS table equals the (hash, cell) pairs
  re-extracted from the retail technique-scan bytes (035084xx..035088xx, 035099xx).
* x64 fixture: the emitted thunks run in-process against a mock image (stock
  replay with exact return word, native skip + selector hand-off, reject trap).
* --attach: scratch copy of attach_ps5_arena.py with the installer added; full
  integrated attach must succeed, the three JMPs are read back from the staged PE.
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
from pathlib import Path

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_tailB import (ANCHORS, EXPORTS, PARAMS, DECLARE, SECOND, WINDOWS,
                                     install_row180_tailB)
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-row180-tailB'
SRC = ROOT / 'crates/skylinevice-arena-host/src/sched/startup_row180_tailB.rs'
IMAGES = [('_decomp/ps5-retail/eboot.elf', True),
          ('target/ps5-boot-current/retail.exe', False)]
SCAN_BLOCKS = ((0x03508483, 0x035088DE - 0x03508483), (0x03509A04, 0x03509A30 - 0x03509A04))


def preflight():
    expected = {va: bytes.fromhex(h) for va, h in (*WINDOWS, *ANCHORS)}
    for path, is_elf in IMAGES:
        full = ROOT / path
        got = dict(zip(expected, observations(full, is_elf, [(va, len(b)) for va, b in expected.items()]),
                       strict=True))
        assert got == expected, (path, [hex(v) for v in expected if got[v] != expected[v]])
        blocks = observations(full, is_elf, list(SCAN_BLOCKS))
        elf_blocks = observations(ROOT / IMAGES[0][0], True, list(SCAN_BLOCKS))
        assert blocks == elf_blocks, path
        scene, patches = bytearray(), []
        install_row180_tailB(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p),
                             lambda rva, n: got[rva - 0x10000][:n])
        assert len(patches) == 3
        print(f'{path}: 3 windows + {len(ANCHORS)} anchors + 2 scan blocks identical; {len(scene)} thunk bytes')
    for bad, original in expected.items():
        for byte in {0, len(original) - 1}:
            damaged = bytearray(original)
            damaged[byte] ^= 1
            data = {**expected, bad: bytes(damaged)}
            scene, patches = bytearray(), []
            try:
                install_row180_tailB(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p),
                                     lambda rva, n: data[rva - 0x10000][:n])
            except ValueError:
                assert not scene and not patches
            else:
                raise AssertionError(f'accepted damaged byte at {bad:#x}+{byte}')
    print(f'{2 * len(expected)} damaged edge bytes all rejected atomically')


def verify_staged(path):
    import pefile

    windows = (*WINDOWS, *ANCHORS)
    spans = [(va, len(bytes.fromhex(h))) for va, h in windows]
    stock = observations(ROOT / IMAGES[0][0], True, spans + list(SCAN_BLOCKS))
    original = {_pe(va): data for (va, _), data in zip(spans, stock[:len(spans)], strict=True)}
    with pefile.PE(str(path), fast_load=True) as pe:
        pe.parse_data_directories(directories=[pefile.DIRECTORY_ENTRY['IMAGE_DIRECTORY_ENTRY_IMPORT']])
        imports = [(entry.name, entry.address - pe.OPTIONAL_HEADER.ImageBase)
                   for dll in pe.DIRECTORY_ENTRY_IMPORT if dll.dll.lower() == b'skylinevice_arena.dll'
                   for entry in dll.imports if entry.name in EXPORTS]
        iats = dict(imports)
        assert len(iats) == len(imports) and set(iats) == set(EXPORTS), imports
        for va, h in ANCHORS:
            assert pe.get_data(_pe(va), len(bytes.fromhex(h))) == original[_pe(va)], hex(va)
        for (va, n), block in zip(SCAN_BLOCKS, stock[len(spans):], strict=True):
            assert pe.get_data(_pe(va), n) == block, hex(va)

        first = _pe(DECLARE[0])
        jump = pe.get_data(first, 5)
        assert jump[:1] == b'\xe9', hex(first)
        base = first + 5 + struct.unpack_from('<i', jump, 1)[0]
        scene, patches = bytearray(), []
        install_row180_tailB(scene, base, iats.__getitem__, lambda *p: patches.append(p),
                            lambda rva, n: original[rva][:n])
        assert len(patches) == 3
        for (va, h), (site, saved, target, opcode) in zip(WINDOWS, patches, strict=True):
            assert site == _pe(va) and saved == h and opcode == b'\xe9'
            section = pe.get_section_by_rva(target)
            assert section and section.Name.rstrip(b'\0') == b'.svtext', hex(target)
            expected = opcode + struct.pack('<i', target - site - 5)
            expected += b'\x90' * (len(bytes.fromhex(h)) - len(expected))
            assert pe.get_data(site, len(expected)) == expected, hex(va)
        assert pe.get_data(base, len(scene)) == bytes(scene), f'thunk mismatch at {base:#x}'
        print(f'{path}: 3 staged jumps, {len(scene)} thunk bytes, anchors and both scans verified')


def selector_table():
    elf = ROOT / IMAGES[0][0]
    data = elf.read_bytes()
    def rd(va, n):
        return data[va + 0x4000: va + 0x4000 + n]
    found = []
    blk = rd(0x03508483, 0x03508900 - 0x03508483)
    pat = re.compile(rb'\x81\x3c[\x91\xb1](....)\x74\x0a\x48\xff[\xc2\xc6]\x48\x39[\xd0\xf0]\x75\xef'
                     rb'(?:\xb2\xff|\xeb\x02\x89\xf2)?\x88\x15(....)', re.S)
    for m in pat.finditer(blk):
        end = 0x03508483 + m.end()
        found.append((struct.unpack('<I', m.group(1))[0], end + struct.unpack('<i', m.group(2))[0]))
    # RSI loop at 035088C9: the result reaches `mov [0BF20ED1], dl` at 035088F2 in DL.
    assert rd(0x035088C9, 7) == bytes.fromhex('813cb16699bccf') and rd(0x035088F2, 2) == b'\x88\x15'
    found.append((0xCFBC9966, 0x035088F8 + struct.unpack('<i', rd(0x035088F4, 4))[0]))
    # Second scan: cmp [rsi+rdx*4], imm ... mov [rip+d], al at 03509A36.
    second = rd(0x035099F6, 0x40)
    m = re.search(rb'\x81\x3c\x96(....)', second)
    assert m
    found.append((struct.unpack('<I', m.group(1))[0], 0x03509A3C + struct.unpack('<i', rd(0x03509A38, 4))[0]))
    text = SRC.read_text(encoding='utf-8')
    table = text[text.index('pub(crate) static SELECTORS'):text.index('struct Prepared')]
    table = re.sub(r'sv_core::sym!\(\x22([^\x22]+)\x22\)', lambda m: hex(sym(m[1])), table)
    table = re.sub(r'\s+', '', table).replace(',)', ')')
    rust = [(int(h.replace('_', ''), 16), int(c_.replace('_', ''), 16))
            for h, c_ in re.findall(r'\(0x([0-9a-fA-F_]+),0x([0-9a-fA-F_]+)\)', table)]
    assert sorted(rust) == sorted(found), (len(rust), len(found))
    assert len(found) == 32 and len({cell for _, cell in found}) == 32
    print('Rust SELECTORS == 32 (hash, cell) pairs re-extracted from the retail scan bytes')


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

    scene_rva, iat_rva, mock_rva, flag_rva, entry_rva = 0x0EE00000, 0x0EE10000, 0x0EE20000, 0x0EE30000, 0x0EE40000
    iat = {b'skylinevice_prepare_row180_billboard_declaration': iat_rva,
           b'skylinevice_row180_tailb_native': iat_rva + 8,
           b'skylinevice_initialize_row180_billboard_roots': iat_rva + 16}
    scene, patches = bytearray(), []
    install_row180_tailB(scene, scene_rva, lambda name: iat[name], lambda *p: patches.append(p),
                         lambda rva, n: _stock_bytes(rva, n))
    emit(scene_rva, scene)
    seed_rva = mock_rva + 0x100
    emit(iat_rva, struct.pack('<QQQ', image + mock_rva, image + flag_rva, image + seed_rva), 0x04)
    # Store SysV RDI, increment the callback count and clobber EAX before restore.
    emit(seed_rva, bytes.fromhex('48b8') + struct.pack('<Q', image + flag_rva + 8)
         + bytes.fromhex('488938ff4008b8adde0000c3'))
    seed_image = c.c_uint64.from_address(image + flag_rva + 8)
    seed_calls = c.c_uint32.from_address(image + flag_rva + 16)
    emit(flag_rva, b'\0', 0x04)
    for site, original, address, opcode in patches:
        emit(site, opcode + struct.pack('<i', address - site - 5) + b'\x90' * (len(bytes.fromhex(original)) - 5))

    # Stock callees return their own return word; continuation stubs return a register.
    emit(_pe(0x03948FC0), bytes.fromhex('488b0424c3'))
    emit(_pe(0x03949320), bytes.fromhex('488b0424c3'))
    emit(_pe(DECLARE[0] + 5), b'\xc3')                    # rejoin: RAX (null store value)
    emit(_pe(0x035088DE), bytes.fromhex('0fb6c2c3'))       # native rejoin 1: DL
    emit(_pe(SECOND[0] + 7), bytes.fromhex('4889d0c3'))    # stock rejoin 2: RDX (loaded [0BF20EA8])
    emit(_pe(0x03509A30), bytes.fromhex('0fb6c0c3'))       # native rejoin 2: AL
    emit(_pe(PARAMS[0] + 5), b'\xc3')                      # rejoin of the call: RAX is the callee result
    cells = {0x0BF20ED1: 0x5A, 0x0BF2AF48: 0xA5, 0x0BF2AF34: 0, 0x0BF20EA8: 0x1122334455667788}
    for cell, value in cells.items():
        emit(_pe(cell), struct.pack('<Q', value), 0x04)

    used = [0]

    def call(site, prelude=b''):
        at = entry_rva + used[0]
        code = prelude + jump(_pe(site), at + len(prelude))
        emit(at, code)
        used[0] += len(code) + 16
        return c.WINFUNCTYPE(c.c_uint64)(image + at)()
    mov_rax = lambda value: bytes.fromhex('48b8') + struct.pack('<Q', value)

    hits = []
    trap_return = entry_rva + 0x8000
    emit(trap_return, bytes.fromhex('b84e000000c3'))
    trap_map = {}
    for site, original, address, opcode in patches:
        trap_map[image + address + next_trap(scene, address - scene_rva)] = image + trap_return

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
    status = lambda value: emit(mock_rva, bytes.fromhex('b8') + struct.pack('<I', value) + b'\xc3')
    try:
        # 03508417: status 0 -> exact stock call (return word = site+5), 1 -> RAX = 0.
        status(0)
        assert call(DECLARE[0]) == image + _pe(DECLARE[0] + 5)
        status(1)
        assert call(DECLARE[0], mov_rax(0xFFFF)) == 0
        status(2)
        assert call(DECLARE[0]) == 0x4E and len(hits) == 1
        # 03508477: flag clear -> stock call; flag set -> DL from 0BF20ED1 at 035088DE.
        assert call(PARAMS[0]) == image + _pe(PARAMS[0] + 5)
        c.c_uint8.from_address(image + flag_rva).value = 1
        assert call(PARAMS[0], mov_rax(0)) == 0x5A
        # 035099F6: flag set -> AX stored to 0BF2AF34, AL = selector, rejoin 03509A30.
        assert seed_calls.value == 0
        got = call(SECOND[0], bytes.fromhex('b834120000'))   # mov eax, 0x1234 (AX live)
        assert got == 0xA5, hex(got)
        assert seed_calls.value == 1 and seed_image.value == image
        assert c.c_uint16.from_address(image + _pe(0x0BF2AF34)).value == 0x1234
        c.c_uint8.from_address(image + flag_rva).value = 0
        assert call(SECOND[0]) == 0x1122334455667788        # stock: RDX = [0BF20EA8]
        assert seed_calls.value == 1
    finally:
        k32.RemoveVectoredExceptionHandler(cookie)
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: stock replay keeps the original return word; native skips 03949320/second scan with the '
          'published selectors; status 2 reaches the focused UD2')


def _stock_bytes(rva, n):
    for va, h in (*WINDOWS, *ANCHORS):
        if _pe(va) == rva:
            return bytes.fromhex(h)[:n]
    raise KeyError(hex(rva))


def next_trap(scene, offset):
    """Offset of the final UD2 of the thunk starting at offset (first 0f 0b after it)."""
    index = bytes(scene).find(b'\x0f\x0b', offset)
    assert index >= 0
    return index - offset


def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)
    at = 'from installers.sched.attach_ps5_row180_ph_g2 import EXPORTS as ROW180_PH_G2, install_row180_ph_g2'
    replace_one(at, at + '\nfrom attach_ps5_row180_tailB import EXPORTS as ROW180_TAILB, install_row180_tailB')
    replace_one('+ ROW180_PH_G2', '+ ROW180_PH_G2 + ROW180_TAILB')
    at = '    install_row180_ph_g2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    replace_one(at, at + '\n    install_row180_tailB(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)')
    script = OUT / 'attach_ps5_arena_tailB.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT / 'retail.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(staged)],
                   cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')})
    assert staged.is_file()
    verify_staged(staged)


def cargo_tests():
    work = OUT / 'arena-host'
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(ROOT / 'crates/skylinevice-arena-host', work, ignore=shutil.ignore_patterns('target'))
    out = work / 'src/startup_output.rs'
    text = out.read_text(encoding='utf-8')
    anchor = '#[path = "sched/startup_row180_hair_graph.rs"]\npub(crate) mod startup_row180_hair_graph;'
    assert anchor in text
    out.write_text(text.replace(anchor, anchor + '\n#[path = "sched/startup_row180_tailB.rs"]\npub(crate) mod startup_row180_tailB;', 1),
                   encoding='utf-8')
    manifest = (work / 'Cargo.toml').read_text(encoding='utf-8')
    manifest = re.sub(r'path\s*=\s*"(\.\./[^"]*)"',
                      lambda m: 'path = "' + (ROOT / 'crates/skylinevice-arena-host' / m.group(1)).resolve().as_posix() + '"',
                      manifest)
    (work / 'Cargo.toml').write_text(manifest, encoding='utf-8')
    if (ROOT / 'Cargo.lock').exists():
        shutil.copy(ROOT / 'Cargo.lock', work / 'Cargo.lock')
    target = str(OUT / 'cargo-target')
    subprocess.run(['cargo', 'test', '--locked', '--release', '--manifest-path', str(work / 'Cargo.toml'),
                    '--target-dir', target, '--lib', 'startup_row180_tailB'], check=True)


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--staged', type=Path)
    p.add_argument('--attach', action='store_true')
    p.add_argument('--cargo', action='store_true')
    args = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    if args.staged:
        verify_staged(args.staged)
    selector_table()
    fixture()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
