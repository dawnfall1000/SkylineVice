"""Offline row 189 vehicle-reader preflight, scratch attach and x64/RTX 5080 fixtures.

  py -3.12 -P tools/title-startup/tests/sched/test_ps5_row189_readers.py [--combined] [--bytes-only] [--scan]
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
import re
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import installers.sched.attach_ps5_row189_readers as readers_edge
import installers.sched.attach_ps5_row189_rest as rest_edge
from tests.sched.test_ps5_row180_nested_subsurface import readers
from tests.sched.test_ps5_row189_rest import fixture_header
from tests.sched.test_ps5_row189_visibility_attachment import SRC, assemble, compile_fixture

ROOT = _SV_ROOT
TOOLS = _SV_START
STOCK = ROOT / 'target/ps5-boot-current/retail.exe'
OTHER = ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'
RS = SRC / 'sched/startup_row189_readers.rs'
pe = readers_edge._pe

# IDA flow chart of 03256CB0 (private copy of retail.i64, sha d85ec19e...): blocks that
# are not reachable once the nonzero edge of the gate 03257B2E is cut.
GATED_RANGES = ((0x03257B3B, 0x03258012), (0x0326025C, 0x032602D9), (0x032603BB, 0x03260403))
CELL_PASS, CELL_STATE = 0x0AAE2448, 0x0AAE244C
GATED_READERS = (0x03257CBC, 0x03257D4C, 0x03257F31, 0x03257F3E)


def rust_table():
    text = RS.read_text(encoding='utf-8')
    body = text[text.index('pub(crate) const READERS'):text.index('pub(crate) fn coverage_complete')]
    return re.findall(r'\(\s*0x([0-9a-f_]+),\s*"([^"]*)",\s*Coverage::(\w+),?\s*\)', body)


def preflight():
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    for path in (STOCK, OTHER):
        pe_bytes = path.read_bytes()
        for read in readers(elf, pe_bytes):
            for site, want in readers_edge._CHECKS:
                got = read(pe(site), len(want) // 2).hex()
                assert got == want, (path, hex(site), want, got)
            for site, want in rest_edge._CHECKS:
                assert read(pe(site), len(want) // 2).hex() == want
        del pe_bytes
    # Rust coverage table mirrors the installer's byte-checked sites.
    table = [(int(a.replace('_', ''), 16), b, c) for a, b, c in rust_table()]
    assert len(table) == 12 and all(c != 'Uncovered' for _, _, c in table), table
    checked = {site for site, _ in readers_edge._CHECKS}
    assert {site for site, _, _ in table} <= checked, sorted(hex(x) for x in {s for s, _, _ in table} - checked)
    for site, _, kind in table:
        inside = any(lo <= site < hi for lo, hi in GATED_RANGES)
        assert inside == (kind == 'GatedByGuard'), (hex(site), kind, inside)
    assert set(GATED_READERS) == {s for s, _, k in table if k == 'GatedByGuard'}
    # The gate window is one basic block (leaders 03257B2E and 03257B3B only).
    assert GATED_RANGES[0][0] == readers_edge.GATE_FALL == readers_edge.GATE + 13
    # No overlap with the row-189 rest installer or any other cut of that module.
    for read in readers(elf, STOCK.read_bytes()):
        patches = {}

        def patch(site, original, entry, opcode):
            assert site not in patches and read(site, len(original) // 2).hex() == original
            patches[site] = (original, entry, opcode)
        scene, iats = bytearray(), {}
        iat = lambda name: iats.setdefault(name, 0x10020000 + 8 * len(iats))
        rest_edge.install_row189_rest(scene, 0x10010000, iat, patch, read)
        scene2 = bytearray()
        readers_edge.install_row189_readers(scene2, 0x10010000 + len(scene), iat, patch, read)
        windows = sorted((s, s + len(o) // 2) for s, (o, _, _) in patches.items())
        assert all(a[1] <= b[0] for a, b in zip(windows, windows[1:])), windows
        gate = patches[pe(readers_edge.GATE)]
        assert gate[0] == readers_edge.GATE_STOCK and gate[2] == b'\xe9'
        break
    print(f'{len(readers_edge._CHECKS)} reader windows match ELF and both PEs; coverage table of {len(table)} '
          f'rows has 0 uncovered; gate window disjoint from the {len(patches) - 1} row-189-rest cuts; {len(scene2)} thunk bytes')
    return scene, scene2, iats, patches


def scan():
    """Independent byte scan: every RIP-relative reference to the cut outputs and the list count."""
    import mmap
    import numpy as np
    base_list = readers_edge.LIST_COUNT - 4  # 16-byte {capacity,count,ptr} list head
    wanted = {base_list: {0x03B13344, 0x0627EF73, 0x081CA2D1, 0x081D86EE, 0x081D86E3}, CELL_PASS: {0x03257CBC, 0x03C5CE88, 0x03C5CF47}, CELL_STATE: {0x03257D4C, 0x03C5CEA3, 0x03C5CEF9},
              readers_edge.LIST_COUNT: {0x00BD61AA, 0x03257B2E, 0x0627EB92, 0x0627F002, 0x08217F92, 0x00BD7420,
                                        0x03B1330C, 0x0627EFBC, 0x081D86C8, 0x00821C19, 0x00B7F73D, 0x0627EF6D}}
    with open(ROOT / '_decomp/ps5-retail/eboot.elf', 'rb') as f:
        m = mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ)
        found = {}
        hits = {}  # (cell, trail) -> displacement offsets
        for shift in range(4):
            base = 0x4000 + shift
            for start in range(base, base + 0x9a00000, 0x1000000):
                n = min(0x400000, (0x4000 + 0x8f692dc - start) // 4)
                if n <= 0:
                    break
                x = np.frombuffer(m, dtype='<i4', offset=start, count=n)
                ends = np.arange(start - 0x4000 + 4, start - 0x4000 + 4 + 4 * n, 4, dtype=np.int64) + x
                for cell in wanted:
                    for trail in (0, 1, 4):  # imm8 / imm32 after the displacement
                        for i in np.flatnonzero(ends == cell - trail):
                            p = start + int(i) * 4
                            modrm = m[p - 1]
                            if modrm & 0xC7 == 0x05:
                                hits.setdefault((cell, trail), set()).add(p - 0x4000)
        # `mov [rip+d], imm32` makes (cell, trail 4) and (cell-4, trail 0) the same displacement, so
        # all watched cells are folded into one set of displacement offsets and compared with the
        # union of the known instruction starts (a displacement lies 1..8 bytes after its start).
        found = set().union(*hits.values())
        starts = set().union(*wanted.values())
        near = {s for s in found if any(1 <= s - st <= 8 for st in starts)}
        assert found == near, sorted(hex(e) for e in found - near)
        covered = {st for st in starts if any(1 <= s - st <= 8 for s in found)}
        assert covered == starts, sorted(hex(e) for e in starts - covered)
    print('independent byte scan: no unlisted RIP-relative reference to AAE2448, AAE244C or D65C1C4')


def combined():
    script = (TOOLS / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    arm = 'export_iat_rva, row189_round2_retarget, read_instructions)'
    assert script.count(arm) == 1
    script = script.replace(arm, 'export_iat_rva, app_retarget, read_instructions)')
    anchor = 'from installers.sched.attach_ps5_row189_rest import EXPORTS as ROW189_REST, install_row189_rest\n'
    assert script.count(anchor) == 1
    script = script.replace(anchor, anchor + 'from installers.sched.attach_ps5_row189_readers import EXPORTS as ROW189_READERS, install_row189_readers\n', 1)
    assert script.count('+ ROW189_REST') == 1
    script = script.replace('+ ROW189_REST', '+ ROW189_REST + ROW189_READERS', 1)
    call = '    install_row189_rest(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    assert script.count(call) == 1
    script = script.replace(call, call + '\n    install_row189_readers(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)', 1)
    scratch = ROOT / 'target/wk-row189r'
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=scratch) as name:
        stage = Path(name)
        changed, output = stage / "installers/abi/attach_ps5_arena.py", stage / 'retail.exe'
        changed.write_text(script, encoding='utf-8')
        env = os.environ.copy()
        env['PYTHONPATH'] = str(TOOLS)
        subprocess.run([sys.executable, str(changed), str(STOCK), str(output)], cwd=TOOLS, env=env, check=True)
        exe = output.read_bytes()
        for symbol in readers_edge.EXPORTS + rest_edge.EXPORTS:
            assert symbol + b'\0' in exe
        _, read = readers(( ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes(), exe)
        assert read(pe(readers_edge.GATE), 1) == b'\xe9'
        assert read(pe(readers_edge.GATE), 13).hex() != readers_edge.GATE_STOCK
        assert read(pe(0x03C5CEA3), 1) == b'\xe9' and read(pe(0x03C5CFB2), 1) == b'\xe8'
        assert read(pe(0x03C5CFB2), 5).hex() != 'e8e9688cfe'
        # Every other reader site is untouched (they are covered by the gate, not patched).
        for site, want in readers_edge._CHECKS[1:]:
            assert read(pe(site), len(want) // 2).hex() == want, hex(site)
        dll = scratch / 'release/skylinevice_arena.dll'
        if dll.exists():
            exports = subprocess.check_output(['llvm-readobj', '--coff-exports', str(dll)], text=True)
            for symbol in readers_edge.EXPORTS:
                assert symbol.decode() in exports, symbol
            print('scratch DLL exports the gate bridge')
    print('Full scratch attach (vehicle cuts armed + reader guard) succeeded.')


def exercise(scene, scene2, iats, patches):
    extra = fixture_header() + """
mod fixture_env { pub fn set(on: bool) { unsafe { if on { std::env::set_var("SKYLINEVICE_ROW189_VEHICLE_CUTS", "1"); } else { std::env::remove_var("SKYLINEVICE_ROW189_VEHICLE_CUTS"); } } } }
#[unsafe(no_mangle)] pub extern "system" fn fixture_setenv(on: u32) { fixture_env::set(on != 0); }
#[unsafe(no_mangle)] pub extern "system" fn fixture_enablement(image: usize) -> u32 { use startup_row189_rest::readers::Enablement as E; match startup_row189_rest::readers::enablement(image) { E::Enabled => 0, E::OptInMissing => 1, E::ReaderUncovered => 2, E::GuardNotInstalled => 3 } }
#[unsafe(no_mangle)] pub extern "system" fn fixture_decide(a: u32, b: u32, c: u32) -> u32 { use startup_row189_rest::readers::{decide, Enablement as E}; match decide(a != 0, b != 0, c != 0) { E::Enabled => 0, E::OptInMissing => 1, E::ReaderUncovered => 2, E::GuardNotInstalled => 3 } }
#[unsafe(no_mangle)] pub extern "system" fn fixture_covered() -> u32 { startup_row189_rest::readers::coverage_complete() as u32 }
#[unsafe(no_mangle)] pub extern "system" fn fixture_gate_direct(image: usize, site: u32) -> u32 { unsafe { startup_row189_rest::readers::skylinevice_row189_readers_gate(image, site) } }
#[unsafe(no_mangle)] pub extern "system" fn fixture_gate_counts(which: u32) -> u64 { let (a, b) = startup_row189_rest::readers::gate_counts(); if which == 0 { a } else { b } }
#[unsafe(no_mangle)] pub extern "system" fn fixture_state_direct(image: usize, id: u32, frame: usize) -> u32 { unsafe { startup_row189_rest::skylinevice_row189_rest_vehicle_state(image, id, frame) } }
#[unsafe(no_mangle)] pub extern "system" fn fixture_has_config(image: usize) -> u32 { startup_row189_rest::vehicle_configuration(image).is_some() as u32 }
#[unsafe(no_mangle)] pub extern "system" fn fixture_retire() -> bool { startup_row189_rest::retire_device() }
"""
    dll = C.WinDLL(str(compile_fixture(extra, tag='row189_readers_fixture')))
    for name, args, res in (('setenv', [C.c_uint32], None), ('enablement', [C.c_size_t], C.c_uint32),
                            ('decide', [C.c_uint32] * 3, C.c_uint32), ('covered', [], C.c_uint32),
                            ('gate_direct', [C.c_size_t, C.c_uint32], C.c_uint32),
                            ('gate_counts', [C.c_uint32], C.c_uint64),
                            ('state_direct', [C.c_size_t, C.c_uint32, C.c_size_t], C.c_uint32),
                            ('has_config', [C.c_size_t], C.c_uint32), ('retire', [], C.c_bool)):
        fn = getattr(dll, 'fixture_' + name)
        fn.argtypes, fn.restype = args, res
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    work, data = 0x10030000, 0x10036000
    base = k.VirtualAlloc(None, work + 0x10000, 0x2000, 0x40)
    assert base
    pages = set()

    def put(rva, blob):
        blob = bytes.fromhex(blob) if isinstance(blob, str) else bytes(blob)
        for page in range(rva & -0x1000, (rva + len(blob) + 0xfff) & -0x1000, 0x1000):
            if page not in pages:
                assert k.VirtualAlloc(base + page, 0x1000, 0x1000, 0x40)
                pages.add(page)
        C.memmove(base + rva, blob, len(blob))

    def run(rva):
        return C.CFUNCTYPE(C.c_uint64)(base + rva)()

    try:
        # decision table: opt-in, coverage, guard each independently required
        for a in (0, 1):
            for b in (0, 1):
                for c in (0, 1):
                    want = 1 if not a else 2 if not b else 3 if not c else 0
                    assert dll.fixture_decide(a, b, c) == want, (a, b, c)
        assert dll.fixture_covered() == 1
        put(0x10010000, scene)
        put(0x10010000 + len(scene), scene2)
        for name, addr in iats.items():
            put(addr, struct.pack('<Q', C.cast(getattr(dll, name.decode()), C.c_void_p).value))
        gate_site = pe(readers_edge.GATE)
        cell = pe(readers_edge.LIST_COUNT)
        put(cell, bytes(4))
        put(pe(readers_edge.GATE_FALL), 'b811000000c3')  # vehicle block stand-in: EAX=0x11
        put(pe(0x03258012), 'b822000000c3')  # no-list continuation: EAX=0x22
        stock_gate = bytes.fromhex(readers_edge.GATE_STOCK)

        # Gate window not yet patched: stock bytes in the image; guard reports it.
        put(gate_site, stock_gate)
        dll.fixture_setenv(0)
        assert dll.fixture_enablement(base) == 1
        dll.fixture_setenv(1)
        assert dll.fixture_enablement(base) == 3  # opted in, but no guard thunk in the image
        assert dll.fixture_enablement(0) == 3
        # Install the emitted guard.
        entry, original, opcode = patches[gate_site][1], patches[gate_site][0], patches[gate_site][2]
        put(gate_site, assemble(gate_site, (opcode.hex(), entry)).ljust(len(stock_gate), b'\x90'))
        assert dll.fixture_enablement(base) == 0
        dll.fixture_setenv(0)
        assert dll.fixture_enablement(base) == 1

        # ---- emitted guard thunk, executed at the gate site (no renderer yet) ----
        put(cell, struct.pack('<I', 0))
        assert run(gate_site) & 0xffffffff == 0x22  # count 0: stock jz taken
        put(cell, struct.pack('<I', 7))
        assert run(gate_site) & 0xffffffff == 0x11  # count != 0, no native config: stock fall through
        assert dll.fixture_gate_counts(0) >= 1 and dll.fixture_gate_counts(1) >= 1
        # bridge contract rejects
        assert dll.fixture_gate_direct(0, readers_edge.GATE) == 2
        assert dll.fixture_gate_direct(base, readers_edge.GATE + 1) == 2

        # ---- vehicle cuts: inert without opt-in, native with it, retired afterwards ----
        assert dll.fixture_init() > 0  # RTX 5080
        key, attach, states, frame = data + 0x400, data + 0x500, data + 0x520, data + 0x1000
        pass_g, state_g, depth_g, raster_g, fxdb = (pe(0x0aae2448), pe(0x0aae244c), pe(0x0e7bb7c0), pe(0x0e7691c6), pe(0x0e3f2000))
        PASS, ID, DEPTH, RASTER = 0x3b, 0x42, 0x0007, 0x05
        put(pass_g, struct.pack('<I', PASS)); put(state_g, bytes(2)); put(depth_g, struct.pack('<H', DEPTH))
        put(raster_g, bytes([RASTER])); put(fxdb, bytes(4))
        put(key, rest_edge._VEHICLE_KEY)
        put(attach, bytes([0x22, 0, 0, 0, 0, 0, 0, 0, 0x14, 0]))
        put(states, struct.pack('<HHBB', ID, DEPTH, RASTER, 0))
        state_site, warm_site = pe(0x03C5CEA3), pe(0x03C5CFB2)
        put(state_site + 7, '4883c4605f5e5dc3')
        for site, (stock, target, opcode) in patches.items():
            if site in (state_site, warm_site):
                put(site, assemble(site, (opcode.hex(), target)).ljust(len(stock) // 2, b'\x90'))
        state_wrap, warm_wrap = work + 0x400, work + 0x800
        absolute = lambda rva: base + rva
        put(state_wrap, assemble(state_wrap, '554889e55657' '4883ec60', '48be' + struct.pack('<Q', absolute(key)).hex(),
                                 '488d7dacb911000000f3a5', 'b8' + struct.pack('<I', ID).hex(),
                                 '49bb' + struct.pack('<Q', absolute(state_site)).hex(), '41ffe3'))
        put(pe(0x025238A0), 'b866000000c3')
        put(warm_wrap, assemble(warm_wrap, '554889e553' '4883ec58',
                                '48b8' + struct.pack('<Q', absolute(states)).hex() + '488945b0c745b801000000',
                                '48b8' + struct.pack('<Q', absolute(attach)).hex() + '488945c0c745c801000000',
                                '31c0bf' + struct.pack('<I', PASS).hex() + 'beffff0f00488d55c0488d4db041b8ffffffff41b9ffffffff5050',
                                ('e8', patches[warm_site][1]), '4883c410' '4883c4585b5dc3'))

        # (a) opt-in off: both cuts replay stock even with a device and the guard installed.
        dll.fixture_setenv(0)
        put(state_g, bytes(2)); run(state_wrap)
        assert C.c_uint16.from_address(base + state_g).value == ID
        assert run(warm_wrap) & 0xffffffff == 0x66  # stock registration ran
        assert dll.fixture_has_config(base) == 0
        put(cell, struct.pack('<I', 7))
        assert run(gate_site) & 0xffffffff == 0x11  # still stock with a nonempty list: nothing native to protect
        # (b) opt-in on but the guard missing from the image: still inert.
        dll.fixture_setenv(1)
        put(gate_site, stock_gate)
        put(state_g, bytes(2)); run(state_wrap)
        assert run(warm_wrap) & 0xffffffff == 0x66 and dll.fixture_has_config(base) == 0
        put(gate_site, assemble(gate_site, (opcode.hex(), entry)).ljust(len(stock_gate), b'\x90'))
        # (c) opt-in on, guard installed, every reader covered: native cuts retained.
        put(state_g, bytes(2)); run(state_wrap)
        assert run(warm_wrap) & 0xffffffff == 0  # native regime skipped the (no-op) stock registration
        assert dll.fixture_has_config(base) == 1
        put(cell, struct.pack('<I', 0))
        assert run(gate_site) & 0xffffffff == 0x22  # empty list: the vehicle block stays unreachable
        put(cell, struct.pack('<I', 7))
        assert dll.fixture_gate_direct(base, readers_edge.GATE) == 2  # vehicle draw requested: focused stop
        assert dll.fixture_retire() is True
        assert dll.fixture_has_config(base) == 0
        assert run(gate_site) & 0xffffffff == 0x11  # retired: stock again
        assert dll.fixture_retire() is False
        dll.fixture_setenv(0)
        dll.fixture_shutdown()
    finally:
        assert k.VirtualFree(base, 0, 0x8000)
    print('Executed reader guard and vehicle cuts: decision table, inert without opt-in or guard, '
          'native on the RTX 5080 with opt-in, empty list -> stock jz, nonempty list -> stop, retirement.')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--combined', action='store_true')
    p.add_argument('--bytes-only', action='store_true')
    p.add_argument('--scan', action='store_true')
    args = p.parse_args()
    scene, scene2, iats, patches = preflight()
    if args.scan:
        scan()
    if args.combined:
        combined()
    if not args.bytes_only:
        exercise(scene, scene2, iats, patches)
