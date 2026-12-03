"""Byte-check and exercise the general effect-name registry miss owner.

    py -3.12 tools/title-startup/tests/effects/test_ps5_effect_registry.py [--attach] [--cargo]

* preflight: the miss-branch window and anchors in the ELF, the baseline PE and the
  integrated r10 PE (read-only); damaged edge bytes are rejected atomically.
* proof: Capstone re-derives the branch (ready check, assertion, ``INT 41``, the
  load-on-miss store and unwind), that RDI/ESI/EBX/RBP are live and unmodified at the
  site, that EBX is the final stock key, and that the byte table behind the hash is the
  ASCII-lower-case/backslash fold the Rust owner (and the FXDB decoder) uses.  The 197
  direct callers are re-counted from the ELF bytes and checked against the classified TSV.
* x64 fixture: the emitted thunk runs in-process: a non-zero owner result returns
  ``RAX`` = object into the stock unwind with every guest register intact; zero replays
  the 10 original bytes into the stock assertion path with RDI/RSI/EBX intact.
* --attach: scratch copy of attach_ps5_arena.py; full attach must exit 0 and the JMP is
  read back from the staged PE.
* --cargo: unit tests of the Rust module (own target dir) in a scratch crate copy.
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
import csv
import ctypes as c
import mmap
import os
import re
import shutil
import struct
import subprocess

import capstone
from capstone import x86_const as X

from installers.effects.attach_ps5_effect_registry import ANCHORS, CHECKED, EXPORTS, SITE, UNWIND, install_effect_registry
from installers.sched.attach_ps5_row188_189 import _pe
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-effreg'
SRC = ROOT / 'crates/skylinevice-arena-host/src/effects/startup_effect_registry.rs'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
ENTRY = 0x03948FC0
IMAGES = [('_decomp/ps5-retail/eboot.elf', True),
          ('target/ps5-boot-current/retail.exe', False),
          ('target/wk-integ-r10/retail.exe', False)]  # read-only comparison
WINDOWS = (SITE, *CHECKED)


def _install(read, scene, patches):
    install_effect_registry(scene, 0x10000000, lambda _: 0x10001000, lambda *p: patches.append(p), read)


def _elf(va, n):
    return observations(ELF, True, [(va, n)])[0]


def preflight():
    expected = {va: bytes.fromhex(h) for va, h in WINDOWS}
    for path, is_elf in IMAGES:
        full = ROOT / path
        assert full.is_file(), path
        got = dict(zip(expected, observations(full, is_elf, [(va, len(b)) for va, b in expected.items()]),
                       strict=True))
        assert got == expected, (path, [hex(v) for v in expected if got[v] != expected[v]])
        scene, patches = bytearray(), []
        _install(lambda rva, n: got[rva - 0x10000][:n], scene, patches)
        assert len(patches) == 1 and patches[0][0] == _pe(SITE[0]) and patches[0][3] == b'\xe9'
        print(f'{path}: miss-branch window + {len(CHECKED)} anchors identical; {len(scene)} thunk bytes')
    # The unwind target is already a TLS-rewrite JMP in the PE; never overwrite it.
    pe_unwind = observations(ROOT / IMAGES[1][0], False, [(UNWIND, 9)])[0]
    assert pe_unwind[0] == 0xE9 and _elf(UNWIND, 9) == bytes.fromhex('64488b0c2500000000'), pe_unwind.hex()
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
    code = _elf(ENTRY, 0x35A)
    insns = list(md.disasm(code, ENTRY))
    by = {i.address: i for i in insns}
    # The branch: cmp ready,1 ; jnz 03949206 ; (SITE) ; ... int 41h at 039491FE.
    cmp_, jnz = by[0x039491D1], by[0x039491D8]
    assert cmp_.mnemonic == 'cmp' and cmp_.operands[1].imm == 1 and cmp_.operands[0].mem.base == X.X86_REG_RIP
    assert cmp_.address + cmp_.size + cmp_.operands[0].mem.disp == 0x0E3F2030  # RetailFxdbCompletionReady
    assert jnz.mnemonic == 'jne' and jnz.operands[0].imm == 0x03949206
    first, second = by[SITE[0]], by[SITE[0] + 3]
    assert (first.mnemonic, first.op_str) == ('mov', 'r14, rdi') and first.size == 3
    assert (second.mnemonic, second.op_str.startswith('rcx, [rbp - 0x130]')) == ('lea', True) and second.size == 7
    assert by[0x039491FE].mnemonic == 'int' and by[0x039491FE].operands[0].imm == 0x41
    assert not any(i.mnemonic in ('call', 'jmp') or X.X86_REG_RIP in (op.mem.base for op in i.operands if op.type == X.X86_OP_MEM)
                   for i in (first, second)), 'site window must be position independent'
    # Registers the thunk marshals are untouched from the function entry to the miss branch.
    # (The only RSI write before it is the hit-only block 03949171..; rdi is restored at 03949315.)
    prior = [i for i in insns if i.address < 0x039491D1 and i.address not in range(0x03949171, 0x03949186)]
    wrote = lambda i, reg: any(r == reg for r in i.regs_access()[1])  # noqa: E731
    assert not [i for i in prior if wrote(i, X.X86_REG_RDI) or wrote(i, X.X86_REG_RSI) or wrote(i, X.X86_REG_RBP)
                and not (i.mnemonic in ('push', 'pop') or i.address < 0x03948FC4)], 'argument registers modified'
    ebx_writes = sorted(i.address for i in prior if wrote(i, X.X86_REG_EBX) and i.mnemonic != 'push')
    assert ebx_writes == [0x039490B0, 0x039490B3, 0x039490B6], [hex(a) for a in ebx_writes]  # final key only
    assert (by[0x039490B0].op_str, by[0x039490B6].op_str) == ('ebx, r8d', 'ebx, r8d')
    # The key mix (stock asm) equals name_hash: Jenkins one-at-a-time then *9, ^>>11, *32769.
    mix = [(i.mnemonic, i.op_str) for i in (by[a] for a in (0x0394909B, 0x039490A6, 0x039490A9, 0x039490AD,
                                                           0x039490B0, 0x039490B3, 0x039490B6))]
    assert mix == [('lea', 'r9d, [rdx + rdx*8]'), ('mov', 'r8d, r9d'), ('shr', 'r8d, 0xb'), ('xor', 'r8d, r9d'),
                   ('mov', 'ebx, r8d'), ('shl', 'ebx, 0xf'), ('add', 'ebx, r8d')], mix
    # Hit return: RAX = [E67DAC0] + offset (0 stays 0), the offset is a u32 -> host objects can not be stored.
    hit = [(by[a].mnemonic, by[a].op_str) for a in (0x0394917A, 0x0394917F, 0x03949191, 0x03949194, 0x03949197)]
    assert hit == [('mov', 'edx, dword ptr [rdx + r8*8 + 4]'), ('mov', 'rax, qword ptr [rip + 0xad3493a]'),
                   ('add', 'rax, rdx'), ('test', 'rdx, rdx'), ('cmove', 'rax, rdx')], hit
    assert 0x0394917F + 7 + 0xAD3493A == 0x0E67DAC0  # base qword_E67DAC0
    # Load-on-miss store (ready == 0 route): relative u32 of the new object.
    assert by[0x0394923F].op_str.startswith('dword ptr [rcx + rdx*8 + 4], esi')
    # The stock unwind this owner jumps to (TLS scope pop) and the shared epilogue.
    assert _elf(UNWIND, 40).hex() == ('64488b0c25000000008b9100f5ffffffca80b930f5ffff00899100f5ffff498b4cd500'
                                      '0f852fffff')
    epi = [(i.mnemonic, i.op_str) for i in md.disasm(_elf(0x0394919B, 0x37), 0x0394919B)]
    assert epi[0][0] == 'mov' and epi[-1] == ('ret', '')
    assert any(m == 'jne' for m, _ in epi) and ('add', 'rsp, 0x108') in epi, epi
    # Byte table behind the stock hash: T[b] == lower(b) with '\' -> '/'.
    lea = by[0x03949068]
    assert lea.mnemonic == 'lea' and lea.operands[1].mem.base == X.X86_REG_RIP
    table = _elf(lea.address + lea.size + lea.operands[1].mem.disp, 256)
    fold = bytes((0x2F if b == 0x5C else b + 32 if 0x41 <= b <= 0x5A else b) for b in range(256))
    assert table == fold, 'g_uiNameHashByteTable is not the lower-case/backslash fold'

    def stock(name):
        edx = 0
        for b in name:
            r11 = ((table[b] + edx) * 1025) & 0xFFFFFFFF
            edx = ((r11 >> 6) ^ r11) & 0xFFFFFFFF
        r9 = (edx * 9) & 0xFFFFFFFF
        r8 = (r9 >> 11) ^ r9
        return (r8 + (r8 << 15)) & 0xFFFFFFFF

    assert stock(b'SF_Solid') == 0x3B987BEE and stock(b'SF_TexTG') == 0x7B280C1D  # IDA ground truth
    assert stock(b'uiMap') == stock(b'uimap') and stock(b'weathering') != stock(b'weatherparticle')
    print('proof: miss branch, live registers, final key mix, hit/miss return, unwind and fold table verified; '
          f'weathering key {stock(b"weathering"):#010x}')


def callers():
    """197 direct callers recounted from the ELF bytes."""
    with ELF.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        phoff, = struct.unpack_from('<Q', data, 32)
        step, n = struct.unpack_from('<HH', data, 54)
        found = set()
        for i in range(n):
            typ, flags, off, va, _, size, _, _ = struct.unpack_from('<II6Q', data, phoff + i * step)
            if typ != 1 or not flags & 1:
                continue
            raw = bytes(data[off:off + size])
            at = raw.find(b'\xe8')
            while at != -1:
                if at + 5 <= len(raw) and va + at + 5 + struct.unpack_from('<i', raw, at + 1)[0] == ENTRY:
                    found.add(va + at)
                at = raw.find(b'\xe8', at + 1)
    with (ROOT / 'target/effect-registry-callers.tsv').open(encoding='utf-8', newline='') as f:
        rows = list(csv.DictReader(f, delimiter='\t'))
    tsv = {int(r['site'], 16) for r in rows}
    assert len(rows) == 197 == len(tsv)
    assert tsv <= found, sorted(hex(a) for a in tsv - found)
    spurious = found - tsv  # data bytes that merely decode to a matching E8; IDA proves code
    counts = {k: sum(r['route'] == k for r in rows) for k in ('native', 'covered', 'uncovered')}
    assert sum(counts.values()) == 197
    print(f'callers: 197 classified {counts}; byte scan found {len(found)} E8 matches ({len(spurious)} non-code)')


def rust_table():
    text = SRC.read_text(encoding='utf-8')
    assert 'skylinevice_effect_registry_lookup' in text and EXPORTS == (b'skylinevice_effect_registry_lookup',)
    assert re.search(r'MISS_BRANCH: u32 = 0x0394_91DA', text) and SITE[0] == 0x039491DA
    rust_names = set(re.findall(r'^\s+"([A-Za-z0-9_]+)",$', text[text.index('CALLER_NAMES'):], re.M))
    with (ROOT / 'target/effect-registry-callers.tsv').open(encoding='utf-8', newline='') as f:
        names = {r['name'] for r in csv.DictReader(f, delimiter='\t')} - {'<dynamic>'}
    assert rust_names == names, (sorted(rust_names ^ names))
    print(f'Rust: export, miss site and {len(names)} caller names agree with the installer/TSV')


def fixture():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k32.VirtualAlloc(None, 0x0F000000, 0x2000, 0x04)
    assert image

    def emit(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image + rva, len(data), 0x1000, prot)
        c.memmove(image + rva, bytes(data), len(data))

    scene_rva, iat_rva, mock_rva, cell_rva, cell2_rva, cell3_rva, drv_rva, frame_rva = (
        0x0EE00000, 0x0EE10000, 0x0EE20000, 0x0EE30000, 0x0EE31000, 0x0EE32000, 0x0EE40000, 0x0EE50000)
    scene, patches = bytearray(), []
    installed = {va: bytes.fromhex(h) for va, h in WINDOWS}
    install_effect_registry(scene, scene_rva, lambda name: iat_rva, lambda *p: patches.append(p),
                            lambda rva, n: installed[rva - 0x10000][:n])
    assert len(patches) == 1
    emit(scene_rva, scene)
    emit(iat_rva, struct.pack('<Q', image + mock_rva), 0x04)
    for rva in (cell_rva, cell2_rva, cell3_rva, frame_rva):
        emit(rva, b'\0' * 256, 0x04)
    # Mock SysV bridge: record rdi,rsi,rdx,rcx,r8 at cell[0..4]; return cell[5].
    emit(mock_rva, b'\x48\xb8' + struct.pack('<Q', image + cell_rva)
         + bytes.fromhex('488938' '48897008' '48895010' '48894818' '4c894020' '488b4028' 'c3'))
    site, original, address, opcode = patches[0]
    assert site == _pe(SITE[0]) and opcode == b'\xe9' and len(bytes.fromhex(original)) == 10
    emit(site, opcode + struct.pack('<i', address - site - 5) + b'\x90' * 5)
    # Original assertion path 039491E4 (mock): record r14, rcx, rdi, rsi, ebx; return a marker.
    emit(_pe(0x039491E4), b'\x49\xbb' + struct.pack('<Q', image + cell2_rva)
         + bytes.fromhex('4d8933' '49894b08' '49897b10' '49897318' '49895b20')
         + b'\x48\xb8' + struct.pack('<Q', 0xDEAD_0000_0000_0041) + b'\xc3')
    # Stock unwind 03949243 (mock): record rax, rbx, rbp, rdi, rsi, r14; return rax untouched.
    emit(_pe(UNWIND), b'\x49\xbb' + struct.pack('<Q', image + cell3_rva)
         + bytes.fromhex('498903' '49895b08' '49896b10' '49897b18' '49897320' '4d897328') + b'\xc3')
    # Win64 driver(rcx -> {name, flags, key, frame}): load guest registers, call the branch site.
    driver = (bytes.fromhex('53' '55' '57' '56' '4156' '4883ec20' '4889c8' '488b38' '488b7008' '8b5810' '488b6818')
              + b'\x49\xbe' + struct.pack('<Q', 0x1414_1414_1414_1414)
              + b'\x48\xb8' + struct.pack('<Q', image + _pe(SITE[0])) + bytes.fromhex('ffd0')
              + bytes.fromhex('4883c420' '415e' '5e' '5f' '5d' '5b' 'c3'))
    emit(drv_rva, driver)
    args = c.create_string_buffer(32)

    def cell(rva, index):
        return c.c_uint64.from_address(image + rva + 8 * index).value

    def run(name, flags, key, ret, bridge):
        for rva in (cell_rva, cell2_rva, cell3_rva):
            c.memset(image + rva, 0, 256)
        c.c_uint64.from_address(image + cell_rva + 40).value = bridge
        c.memmove(image + frame_rva + 8, struct.pack('<Q', ret), 8)
        struct.pack_into('<QQQQ', args, 0, name, flags, key, image + frame_rva)
        return c.WINFUNCTYPE(c.c_uint64, c.c_void_p)(image + drv_rva)(c.addressof(args))

    try:
        NAME, FLAGS, KEY = 0xAAAA_BBBB_CCCC_0001, 0x1111_2222_3333_0001, 0x9E37_79B9
        RET, OBJ = image + _pe(0x0252F38E), 0x0000_7FF6_1234_5000
        got = run(NAME, FLAGS, KEY, RET, OBJ)
        assert got == OBJ, hex(got)
        assert [cell(cell_rva, i) for i in range(5)] == [image, NAME, FLAGS, KEY, RET]  # SysV marshalling
        # Stock unwind reached with RAX = object and every guest register unchanged.
        assert [cell(cell3_rva, i) for i in range(6)] == [OBJ, KEY, image + frame_rva, NAME, FLAGS,
                                                          0x1414_1414_1414_1414], [hex(cell(cell3_rva, i)) for i in range(6)]
        assert cell(cell2_rva, 0) == 0 and cell(cell2_rva, 3) == 0, 'assertion path must not run'
        got = run(NAME, FLAGS, KEY, RET, 0)
        assert got == 0xDEAD_0000_0000_0041, hex(got)
        # Replayed original bytes: r14 = rdi, rcx = rbp - 0x130; arguments intact.
        assert [cell(cell2_rva, i) for i in range(5)] == [NAME, image + frame_rva - 0x130, NAME, FLAGS, KEY]
        assert cell(cell3_rva, 0) == 0, 'unwind must not run for a refused name'
        assert [cell(cell_rva, i) for i in range(5)] == [image, NAME, FLAGS, KEY, RET]
    finally:
        k32.VirtualFree(image, 0, 0x8000)
    print('x64: owner result returns RAX=object through the stock unwind with all guest registers intact; '
          'zero replays the 10 original bytes into the assertion path')


def scratch_attach():
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')

    def replace_one(before, after):
        nonlocal source
        assert source.count(before) == 1, before
        source = source.replace(before, after, 1)

    at = 'from installers.sched.attach_ps5_row180_tailB import'
    replace_one(at, 'from installers.effects.attach_ps5_effect_registry import EXPORTS as EFFECT_REGISTRY, install_effect_registry\n' + at)
    # Append last in both the IAT names and the install sequence (earlier ordinals and thunk
    # displacements stay put), after whatever the tree currently ends with.
    names_end = ('+ ROW180_WEATHERING2\n' if '+ ROW180_WEATHERING2\n' in source
                 else '+ ROW180_TAIL + ROW180_C08_LANES\n')
    replace_one(names_end, names_end.rstrip('\n') + ' + EFFECT_REGISTRY\n')
    hook = '    install_rawview_pool(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    w2 = '    install_row180_weathering2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    hook = hook + w2 if hook + w2 in source else hook
    replace_one(hook, hook + '    install_effect_registry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n')
    script = OUT / 'attach_scratch.py'
    script.write_text(source, encoding='utf-8')
    staged = OUT / 'retail-effreg.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py', '-3.12', '-B', str(script), str(ROOT / 'target/ps5-boot-current/retail.exe'), str(staged)],
                   cwd=ROOT, check=True, env={**os.environ, 'PYTHONPATH': str(ROOT / 'tools/title-startup')})
    (data,) = observations(staged, False, [(SITE[0], 10)])
    assert data[0] == 0xE9 and data[5:] == b'\x90' * 5, data.hex()
    print('full integrated scratch attach: exit 0, miss-branch JMP read back from the staged PE')


def cargo_tests():
    work = OUT / 'crate'
    if work.exists():
        shutil.rmtree(work)
    shutil.copytree(ROOT / 'crates/skylinevice-arena-host', work, ignore=shutil.ignore_patterns('target'))
    out = work / 'src/startup_output.rs'
    text = out.read_text(encoding='utf-8').replace('\r\n', '\n')
    module = '#[path = "effects/startup_effect_registry.rs"]\npub(crate) mod startup_effect_registry;'
    anchor = '#[path = "sched/startup_row180_next.rs"]\npub(crate) mod startup_row180_next;'
    assert anchor in text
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
                    '--target-dir', str(OUT / 'cargo'), '--lib', 'startup_effect_registry', '--', '--test-threads=1',
                    '--nocapture'], check=True,
                   env={**os.environ, 'CARGO_BUILD_JOBS': '2', 'CMAKE_BUILD_PARALLEL_LEVEL': '1'})


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    p.add_argument('--cargo', action='store_true')
    args = p.parse_args()
    OUT.mkdir(parents=True, exist_ok=True)
    preflight()
    proof()
    callers()
    rust_table()
    fixture()
    if args.attach:
        scratch_attach()
    if args.cargo:
        cargo_tests()
