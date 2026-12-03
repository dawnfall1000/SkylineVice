"""Byte-check and execute emitted row 181 rest thunks without launching retail."""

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
import json
import os
import shutil
import struct
import subprocess
from pathlib import Path

import installers.sched.attach_ps5_row181_rest as cut
from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from tests.sched.test_ps5_row180_nested_subsurface import readers

ROOT = _SV_ROOT
PE = cut._pe


def check_terrain_backing(read_elf, read_pe):
    """Qualify the still-stock terrain resource routes before enabling any new owner."""
    expected = {
        0x0643DB9C: '488b0dd5dc370848890748894f08',  # Warmup's original interner key writes.
        0x0643DC22: 'e869ca42fd', 0x0643DC57: 'e834ca42fd', 0x0643DC8C: 'e8ffc942fd',
        0x0643DCD6: 'e8a5079102', 0x0643DD8F: 'e89c0b9102',
        0x0643E14D: 'e87edb78fb', 0x0643E184: 'e847db78fb', 0x0643E1BB: 'e810db78fb',
        0x0643E1F6: 'e845d49afd', 0x0643E250: 'e8bbd942fd', 0x0643E284: 'e8b7f8f1fa',
        0x0643E2E2: '488b051fd7f205', 0x0643E305: '488b0d04d7f205', 0x0643E321: '488b0df0d6f205',
        0x0643E33D: '488b0d8cdff205', 0x0643E35D: '488b0de4d6f205', 0x0643E375: 'c605fc11f30501',
        0x09D1B732: '0801', 0x09ABCB70: '0000803f000000000000803f0000803f',
    }
    for elf, raw in expected.items():
        want = bytes.fromhex(raw)
        assert bytes(read_elf(PE(elf), len(want))) == want, f'ELF terrain shape anchor {elf:08x}'
        assert bytes(read_pe(PE(elf), len(want))) == want, f'PE terrain shape anchor {elf:08x}'
    print(f'{len(expected)} terrain warmup, keyed, atlas, BC and paged anchors checked; BC roots, paged image and page table stay on their entry owners')


def run(read_elf, read_pe):
    check_terrain_backing(read_elf, read_pe)
    scene, iat, code_rva, data = 0x10100000, 0x10110000, 0x10120000, 0x10130000
    code, imports, patches, windows = bytearray(), {}, {}, set()

    def compare(rva, size):
        blob = bytes(read_elf(rva, size))
        assert bytes(read_pe(rva, size)) == blob, f"baseline differs at {rva:#x}"
        windows.add((rva, size))
        return blob

    def retarget(rva, raw, target, opcode):
        assert rva not in patches and opcode == b"\xe9"
        patches[rva] = target, bytes.fromhex(raw)

    cut.install_row181_rest(code, scene, lambda n: imports.setdefault(n, iat + 8 * len(imports)), retarget, compare,
                            standalone_grid=True)
    for rva, _ in windows:
        writes = []

        def damaged(addr, size):
            good = bytes(read_elf(addr, size))
            return bytes((good[0] ^ 1,)) + good[1:] if addr == rva else good

        try:
            cut.install_row181_rest(bytearray(), scene, imports.__getitem__, lambda *a: writes.append(a), damaged,
                                    standalone_grid=True)
        except ValueError:
            assert not writes
        else:
            raise AssertionError(f"accepted damaged window at {rva:#x}")
    print(f"{len(patches)} windows patched; {len(windows)} anchors match ELF/baseline PE and reject corruption")

    kernel = C.WinDLL("kernel32", use_last_error=True)
    alloc, free = kernel.VirtualAlloc, kernel.VirtualFree
    alloc.argtypes, alloc.restype = (C.c_void_p, C.c_size_t, C.c_uint, C.c_uint), C.c_void_p
    free.argtypes, free.restype = (C.c_void_p, C.c_size_t, C.c_uint), C.c_int
    base = alloc(None, data + 0x10000, 0x2000, 0x40)
    if not base:
        raise C.WinError(C.get_last_error())

    def put(rva, blob):
        blob = bytes.fromhex(blob) if isinstance(blob, str) else bytes(blob)
        for page in range(rva & -0x1000, (rva + len(blob) + 0xfff) & -0x1000, 0x1000):
            if not alloc(base + page, 0x1000, 0x1000, 0x40):
                raise C.WinError(C.get_last_error())
        C.memmove(base + rva, blob, len(blob))

    def word(rva, value):
        put(rva, struct.pack("<Q", value))

    def result(rva, count):
        return struct.unpack("<" + "Q" * count, C.string_at(base + rva, count * 8))

    def stub(t):
        put(t.base, t.code)

    assert {site for site, _ in cut.TERRAIN_UNLOWERED_CALLS} == {
        0x0354AB6F, 0x0354AE19, 0x0354D139, 0x0354DB7B, 0x0354DE05, 0x0354DFAD, 0x0354E54F,
    }
    # Each emitted thunk ends in its own reject UD2. Only that exact RIP is
    # recoverable during a negative case; unrelated faults still fail the test.
    starts = sorted(target for target, _ in patches.values())
    thunk_ends = dict(zip(starts, starts[1:] + [scene + len(code)]))
    stop_type = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    add_handler, remove_handler = kernel.AddVectoredExceptionHandler, kernel.RemoveVectoredExceptionHandler
    add_handler.argtypes, add_handler.restype = (C.c_ulong, stop_type), C.c_void_p
    remove_handler.argtypes, remove_handler.restype = (C.c_void_p,), C.c_ulong
    CAP, STATUS, OUT, SAVED = data, data + 0x50, data + 0x80, data + 0xb0
    WARM_CAP, OBJECT_CAP, OBJECT_RESULT = data + 0xc0, data + 0x100, data + 0x140
    INTERN_CAP, INTERN_RESULT = data + 0x150, data + 0x178
    EPI = code_rva + 0x800

    def code_jump(src, dst):
        t = _Thunk(src)
        t.rel("e9", dst)
        stub(t)

    def call_at(site, args="", caller=0):
        h = _Thunk(code_rva)
        h.raw("555756534154415541564157")  # Keep Win64 nonvolatiles used by stock.
        h.rel("488925", SAVED)
        h.raw("4883ec28")
        h.rel("488d05", PE(caller))
        h.raw("48894424084889e5")  # Synthetic original RBP with [rbp+8].
        h.raw(args)
        h.rel("e9", PE(site))
        stub(h)
        return C.CFUNCTYPE(C.c_uint64)(base + code_rva)()

    def expect_stop(site, args="", entry=None):
        target = patches[PE(site)][0]
        stop_at = thunk_ends[target] - 2
        assert code[stop_at - scene:stop_at - scene + 2] == b"\x0f\x0b"
        hits = []

        @stop_type
        def handler(info):
            # EXCEPTION_POINTERS contains the exception record and x64 CONTEXT;
            # Rip is at CONTEXT+0xf8. Leave all other faults unhandled.
            rip = C.c_uint64.from_address(info[1] + 0xf8)
            if C.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value != base + stop_at:
                return 0
            hits.append(rip.value)
            rip.value = base + EPI
            return -1

        handle = add_handler(1, handler)
        assert handle
        try:
            call_at(site if entry is None else entry, args)
        finally:
            assert remove_handler(handle)
        assert hits == [base + stop_at], f"missing focused stop at {site:#x}"

    try:
        put(scene, code)
        for rva, (target, raw) in patches.items():
            put(rva, b"\xe9" + struct.pack("<i", target - rva - 5) + b"\x90" * (len(raw) - 5))
        epi = _Thunk(EPI)
        epi.rel("488905", OUT)
        epi.rel("48890d", OUT + 8)
        epi.rel("48893d", OUT + 16)
        epi.rel("48891d", OUT + 24)
        epi.rel("4c8935", OUT + 32)
        epi.rel("488b25", SAVED)
        epi.raw("415f415e415d415c5b5e5f5dc3")
        stub(epi)
        for index, (name, sym) in enumerate(cut._SYMBOLS.items()):
            target = code_rva + 0x1000 + index * 0x80
            word(imports[sym], base + target)
            t = _Thunk(target)
            t.rel("4c8d15", {"terrain_warmup": WARM_CAP, "terrain_object": OBJECT_CAP}.get(name, CAP))
            t.raw("49893a498972084989521049894a18488b042449894220")
            if name == "terrain_object":
                t.rel("488b05", OBJECT_RESULT)
            else:
                t.rel("8b05", STATUS)
            t.raw("c3")
            stub(t)
        for fn in (0x03948FC0, 0x02C1F370, 0x08D4E790):
            t = _Thunk(PE(fn))
            t.rel("4c8d15", CAP)
            t.raw("49893a498972084989521049894a18488b042449894220488b44240849894228")
            t.raw("b844330000c3")
            stub(t)

        for i, (site, raw, idx) in enumerate(cut.LOOKUPS):
            cont = PE(site + len(bytes.fromhex(raw)))
            code_jump(cont, EPI)
            word(STATUS, 1)
            assert call_at(site, "bf78563412be67452301") == 0
            assert result(CAP, 4) == (base, idx, 0x12345678, 0x01234567)
            word(STATUS, 0)
            assert call_at(site, "bf78563412be67452301") == 0x3344
            assert result(CAP, 5)[0:2] == (0x12345678, 0x01234567)
            assert result(CAP, 5)[4] == base + cont
        site, _ = cut.TERRAIN_LOOKUP
        cont = site + 5
        # Execute the original pointer publication; the native bridge stores no guest object.
        put(PE(cont), read_elf(PE(cont), 7))
        code_jump(PE(cont + 7), EPI)
        word(PE(0x0C36C290), 0x7777)
        for status, expected in ((0, 0x3344), (1, 0)):
            word(STATUS, status)
            assert call_at(site, "bf78563412be67452301") == expected
            assert result(PE(0x0C36C290), 1)[0] == expected
            if status:
                assert result(CAP, 4) == (base, 0, 0x12345678, 0x01234567)
            else:
                assert result(CAP, 5)[4] == base + PE(cont)
        site, raw = cut.TERRAIN_SCAN
        # Lookup fixture intercepted D8D7 to observe the store in isolation.
        code_jump(PE(site), patches[PE(site)][0])
        join = 0x0643D92E
        selectors = PE(0x0C36C298)
        put(PE(join), read_elf(PE(join), 13))
        code_jump(PE(join + 13), EPI)
        put(PE(0x0643E092), read_elf(PE(0x0643E092), 14))
        stub_effect = data + 0x2000
        put(stub_effect + 0xcf8, b"\x34\x12")
        code_jump(PE(site + len(bytes.fromhex(raw))), EPI)
        for status, expected in ((0, 0x1234), (0x13d27, [0x27, 0x3d]), (0x1ff07, [7, 255]), (0x20000, [255, 255])):
            put(selectors, b"\xcc\xcc")
            word(STATUS, status)
            h = _Thunk(code_rva + 0x700)
            h.rel("488d05", stub_effect)
            h.rel("e9", PE(site))
            stub(h)
            returned = call_at(code_rva + 0x700 - 0x10000)
            actual = list(C.string_at(base + selectors, 2)) if status else result(OUT, 2)[1]
            assert actual == expected, (hex(status), actual, expected, hex(base), hex(returned), result(CAP, 4), result(OUT, 2))
        site, raw = cut.TERRAIN_WARMUP
        recipe_cell, recipe = PE(0x0C36C2B0), data + 0x600
        native_effect = data + 0x3000
        vertex = 0x1234567887654321
        word(PE(0x0E7BB878), vertex)
        put(PE(0x09ABCB70), read_elf(PE(0x09ABCB70), 16))
        cont, end = site + len(bytes.fromhex(raw)), 0x0643DBC2
        put(PE(cont), read_elf(PE(cont), end - cont))
        code_jump(PE(end), EPI)
        t = _Thunk(PE(0x0252DC90))
        t.rel("4c8d15", INTERN_CAP)
        t.raw("49893a498952084d894210488b042449894218")  # RDI, RDX, R8, original return word
        t.rel("488b05", INTERN_RESULT)
        t.raw("c3")
        stub(t)
        h = _Thunk(code_rva + 0x700)
        h.rel("488d3d", recipe)
        h.rel("4c8d05", stub_effect)
        h.rel("e9", PE(site))
        stub(h)
        warm_entry, warm_args = code_rva + 0x700 - 0x10000, "b903000000be0f090000"
        for status, effect in ((0, stub_effect), (1, native_effect)):
            index = status + 1
            words, passes = data + 0x4000 + status * 0x100, data + 0x4200 + status * 0x100
            handle, record = base + data + 0x4400 + status * 8, base + data + 0x4500 + status * 8
            word(effect + 0xc68, base + words)
            word(effect + 0xc78, base + passes)
            put(words + 3 * 4, struct.pack("<I", index << 15))
            word(passes + index * 8, handle)
            word(INTERN_RESULT, record)
            word(OBJECT_RESULT, base + native_effect)
            word(OBJECT_CAP, 0)
            word(STATUS, status)
            word(recipe_cell, 0x7777)
            put(recipe, bytes(32))
            put(recipe + 0x16, b"\x5a")
            assert call_at(warm_entry, warm_args) == record
            assert result(WARM_CAP, 2) == (base, base + recipe)
            assert result(OBJECT_CAP, 1)[0] == (base if status else 0)
            assert result(INTERN_CAP, 4) == (base + recipe, base + words, base + effect, base + PE(0x0643DBB3))
            assert result(recipe, 2) == (handle, vertex)
            assert C.string_at(base + recipe + 0x16, 1) == b"\x11"
            assert result(recipe_cell, 1)[0] == record
        for status, obj in ((1, 0), (1, 1), (2, base + native_effect)):
            word(STATUS, status)
            word(OBJECT_RESULT, obj)
            word(INTERN_CAP, 0)
            word(recipe_cell, 0x7777)
            put(recipe + 0x16, b"\x5a")
            expect_stop(site, warm_args, entry=warm_entry)
            assert result(INTERN_CAP, 1)[0] == 0
            assert result(recipe_cell, 1)[0] == 0x7777
            assert C.string_at(base + recipe + 0x16, 1) == b"\x5a"

        effect_cell = PE(0x0C36C290)
        word(effect_cell, base + stub_effect)
        for site, raw, move in cut.TERRAIN_OBJECT_READS:
            code_jump(PE(site + len(bytes.fromhex(raw))), EPI)
            output = {"4889c3": 3, "4989c6": 4}[move]
            for obj, expected in ((0, base + stub_effect), (base + native_effect, base + native_effect)):
                word(OBJECT_RESULT, obj)
                word(OBJECT_CAP, 0)
                assert call_at(site, "b877665544") == 0x44556677  # RAX survives both paths.
                assert result(OBJECT_CAP, 1)[0] == base
                assert result(OUT, 5)[output] == expected
                assert result(effect_cell, 1)[0] == base + stub_effect
            word(OBJECT_RESULT, 1)
            expect_stop(site)

        site, raw = cut.TERRAIN_RECORD_READ
        code_jump(PE(site + len(bytes.fromhex(raw))), EPI)
        word(STATUS, 0)
        for record in (0x1234, base + data + 0x4500):
            word(recipe_cell, record)
            word(CAP, 0)
            call_at(site, "b9ccbbaa99")
            assert result(CAP, 1)[0] == base
            assert result(OUT, 2)[1] == record
        word(STATUS, 2)
        expect_stop(site)

        for site, raw in cut.TERRAIN_UNLOWERED_CALLS:
            cont = PE(site + 5)
            stock = site + 5 + struct.unpack_from("<i", bytes.fromhex(raw), 1)[0]
            code_jump(cont, EPI)
            t = _Thunk(PE(stock))
            t.rel("48893d", INTERN_CAP)
            t.raw("b844330000c3")
            stub(t)
            args = "bf78563412"
            word(STATUS, 0)
            word(INTERN_CAP, 0)
            assert call_at(site, args) == 0x3344
            assert result(INTERN_CAP, 1)[0] == 0x12345678
            for status in (0x13d27, 0x20000):
                word(STATUS, status)
                word(INTERN_CAP, 0)
                expect_stop(site, args)
                assert result(INTERN_CAP, 1)[0] == 0
        print("synthetic x64: terrain lookup/selectors, stock/native warmup interning and publication, object/record readers and seven focused dispatch stops")
        for site, _, idx, rejoin, _, caller in cut.SCANS:
            code_jump(PE(rejoin), EPI)
            word(STATUS, 0x12d)
            call_at(site, "31c031dbb9a1a2a3a4", caller or 0)
            assert result(CAP, 2) == (base, idx)
            assert result(OUT, 2)[0 if idx == 2 else 1] & 0xff == 0x2d
        for site, _, destructor in cut.SCOPE_RETIRE:
            code_jump(PE(destructor), EPI)
            word(STATUS, 0x102)
            call_at(site, "bf21436587")
            assert result(CAP, 2) == (base, 0x87654321)
        site, _ = cut.UPLOAD
        code_jump(PE(site + 5), EPI)
        for state, expected in ((0, 0x3344), (1, 1), (3, 0x3344)):
            word(STATUS, state)
            args = "bf78563412be67452301ba43215687b92211000048c7042478563412"
            assert call_at(site, args, 0x0650D415) == expected
            capture = result(CAP, 6)
            if state == 1:
                assert capture[0] == base and capture[1] == capture[2] + 0xd0
            else:
                assert capture == (0x12345678, 0x01234567, 0x87562143, 0x1122, base + PE(site + 5), 0x12345678)
        grid_shell = data + 0x300
        put(grid_shell, bytes(0x78))
        for site, raw, mode, join in cut.GRID:
            h = _Thunk(code_rva + 0x700)
            h.rel("488d1d", grid_shell)
            h.rel("e9", PE(site))
            stub(h)
            code_jump(PE(site + len(bytes.fromhex(raw))), EPI)
            code_jump(PE(join), EPI)
            # Invoke through a register-setup stub; native and stock retain
            # the title shell's +54 flags and only stock executes alias clear.
            mode_args = "41bc02000000"
            for status in (0, 1):
                word(STATUS, status)
                word(grid_shell + 0x58, 0x1122334455667788)
                call_at((code_rva + 0x700) - 0x10000, mode_args, 0x0643DB32)
                assert result(CAP, 4)[0:2] == (base, base + grid_shell)
                assert result(CAP, 4)[3] == mode
                assert result(grid_shell + 0x50, 1)[0] >> 32 == 2
                alias_marker = 0x1122334400000000 if mode == 1 and status == 0 else 0x1122334455667788
                assert result(grid_shell + 0x58, 1)[0] == alias_marker
        site, raw = cut.ATLAS_PUBLISH
        cont = PE(site + len(bytes.fromhex(raw)))
        code_jump(cont, EPI)
        for status in (0, 1):
            word(STATUS, status)
            word(OUT + 16, 0)
            assert call_at(site, "48b8efbeadde00000000") == 0xdeadbeef  # RAX of the stock call survives
            assert result(CAP, 1)[0] == base and result(OUT + 16, 1)[0] == 0x60  # original `mov edi,0x60` replayed
        site, raw = cut.ATLAS_RETIRE
        cont = PE(site + 5)
        code_jump(cont, EPI)
        word(STATUS, 0)
        assert call_at(site) == 0x3344  # native retire first, then the stock 08D4E790 with its original return word
        assert result(CAP, 5)[4] == base + cont
        word(STATUS, 2)
        assert b"\x0f\x0b" in bytes(code)  # a failed native retire/publish reaches the focused UD2
        print("synthetic x64: four native/stock lookups and selector scans, four scope teardown branches, upload native/stock/error continuations, two grid splice paths")
    finally:
        free(base, 0, 0x8000)


RUST_FIXTURE = r'''
    use ash::vk;
    use startup_row181_rest::*;
    let mut image = vec![0u8; 0x0e80_0000];
    let base = image.as_mut_ptr() as usize;
    assert_eq!(unsafe { skylinevice_row181_rest_terrain_lookup(base, 0, base + 0x10000 + 0x09c6ab8c, 0) }, 0);
    assert_eq!(skylinevice_row181_rest_terrain_selectors(base), 0);
    assert_eq!(unsafe { skylinevice_row181_rest_terrain_warmup(base, 0) }, 0);
    if let Some(path) = std::env::var_os("SKYLINE_TERRAIN_ARCHIVE") {
        terrain_archive_fixture(base, &path);
    }
    let mut frame = [0usize; 16];
    let mut spill = [0usize; 130];
    let sp = spill.as_mut_ptr() as usize;
    let bp = frame.as_mut_ptr() as usize;
    let shell = base + 0x10000 + 0x0bf69680;
    let rsp = sp + 0xd0;
    let call = || unsafe { skylinevice_row181_rest_upload(base, bp, sp) };
    let put = |at: usize, n: usize| unsafe { (at as *mut usize).write_unaligned(n) };
    let word = |at: usize| unsafe { (at as *const usize).read_unaligned() };
    let seed: Vec<_> = (0..432).map(|i| (i * 11) as u8).collect();
    put(sp + 32, shell); put(sp + 40, 27); put(sp + 48, 16); put(sp + 56, 1);
    put(sp + 24, rsp + 0x18); put(sp + 16, 0x104);
    put(rsp + 0x18, rsp + 0x40); put(rsp + 0x20, 432);
    unsafe { std::ptr::copy_nonoverlapping(seed.as_ptr(), (rsp + 0x40) as *mut u8, 432) };
    assert_eq!(call(), 0); // wrong ancestry
    put(bp + 8, base + 0x10000 + 0x0650d415);
    assert_eq!(call(), 3); // no renderer: no publication
    assert!(water_upload(base).unwrap().is_none());
    assert_eq!(word(shell + 8), 0);
    assert!(crate::renderer_resources::skylinevice_initialize_renderer_pool(16));
    keyed_terrain_fixture(base);
    terrain_pages_fixture(base);
    assert_eq!(call(), 1);
    assert_eq!(word(shell + 8), 0x0104_0010_0000_001b);
    assert_eq!(word(shell + 0x10), 0x1601);
    assert_eq!(word(shell + 0x18), 0);
    assert_eq!(word(shell + 0x28), 0);
    let lease = water_upload(base).unwrap().unwrap();
    assert_ne!(lease.handle(), vk::Buffer::null());
    assert_eq!(call(), 1);
    assert!(std::sync::Arc::ptr_eq(&lease, &water_upload(base).unwrap().unwrap()));
    assert_eq!(skylinevice_row181_rest_water_retire(base), 0);
    assert!(water_upload(base).unwrap().is_none());
    let mut owned = std::sync::Arc::try_unwrap(lease).ok().unwrap();
    let contents = unsafe { std::slice::from_raw_parts(owned.map_coherent().unwrap(), seed.len()) };
    assert_eq!(contents, seed);
    drain_water().unwrap();
    let mut outer = [0usize; 60];
    let outer_bp = outer.as_mut_ptr() as usize + 0x100;
    let mut inner = [0usize; 36];
    let inner_bp = inner.as_mut_ptr() as usize + 0x80;
    let mut grid = [0usize; 15];
    let grid = grid.as_mut_ptr() as usize;
    let cell = base + 0x10000 + 0x0c36ba50;
    let source = base + 0x10000 + 0x0c36ba68;
    put(cell, grid);
    put(inner_bp, outer_bp);
    put(inner_bp + 8, base + 0x10000 + 0x0643db32);
    put(outer_bp + 8, base + 0x10000 + 0x0643d87d);
    put(inner_bp - 0x48, outer_bp - 0xa0);
    put(inner_bp - 0x40, 4);
    put(inner_bp + 0x10, 2);
    put(inner_bp + 0x18, 0x2d);
    put(outer_bp - 0xa0, source);
    put(outer_bp - 0x98, 0x800);
    let grid_op = |op| unsafe { skylinevice_row181_rest_grid(base, grid, inner_bp, op) };
    assert_eq!(grid_op(1), 0);
    assert_eq!(grid_op(0), 1);
    assert!(terrain_grid_ranges(base, grid).unwrap().is_none());
    assert_eq!(grid_op(1), 1);
    let ranges = terrain_grid_ranges(base, grid).unwrap().unwrap();
    let bindings = ranges.each_ref().map(|r| r.binding());
    assert!(bindings.iter().all(|b| b.range == 0x800 && b.offset == 0 && b.buffer != vk::Buffer::null()));
    assert_ne!(bindings[0].buffer, bindings[1].buffer);
    assert_ne!(bindings[0].buffer, bindings[2].buffer);
    assert_ne!(bindings[1].buffer, bindings[2].buffer);
    for i in [0, 8, 0x10, 0x58, 0x60, 0x68] { assert_eq!(word(grid + i), 0); }
    assert_eq!(skylinevice_row181_rest_grid_state(base, grid, 1), 0);
    assert!(terrain_grid_ranges(base, grid).unwrap().is_none());
    assert_eq!(ranges[0].binding().buffer, bindings[0].buffer);
    println!("Vulkan water/grid: byte-exact mapped seed, three distinct grid roots, TLS-separated alias publication and retained leases");
    use startup_row180_named_scopes::{skylinevice_prepare_row180_generic_scope as claim,
        skylinevice_project_row180_named_scope as project, skylinevice_retire_row180_generic_scope as retire};
    #[repr(align(16))]
    struct ScopeShell([u64; 11]);
    let mut shells = [ScopeShell([0; 11]), ScopeShell([0; 11]), ScopeShell([0; 11]), ScopeShell([0; 11])];
    let mut projected = [0; 4];
    for (i, (hash, kind, policy)) in [(0x9fb9b300, 1, 2), (0xa53b890a, 2, 1), (0x978cc0ff, 1, 2), (0x4d3c273f, 2, 1)].into_iter().enumerate() {
        let shell = shells[i].0.as_mut_ptr().cast::<u8>();
        let cell = (base + 0x10000 + 0x0bf68950 + 8*i) as *mut usize;
        assert_eq!(unsafe { claim(base as *const u8, cell, shell, hash, kind, policy) }, 1);
        assert_eq!(shells[i].0[1], u64::from(hash));
        assert_eq!(shells[i].0[10], 0);
        projected[i] = project(base, shell as usize);
        assert_ne!(projected[i] & 0x100, 0);
        assert!(!projected[..i].contains(&projected[i]));
        unsafe { cell.write(shell as usize) }; // stock metadata/cell continuation
    }
    for i in [1, 0, 3, 2] {
        let shell = shells[i].0.as_mut_ptr().cast::<u8>();
        assert_eq!(unsafe { retire(base as *const u8, shell) }, 0);
        assert_eq!(project(base, shell as usize), 0);
    }
    println!("Water scope registry: four distinct real claims, null completion addresses, stock-order retirement");
'''


T3_FIXTURE = r'''
    pub(crate) fn terrain_pages_fixture(image: usize) {
        use crate::startup_output::startup_transient_transition::acquire_transient_texture;
        use crate::startup_prim_keyedtarget::{acquire_transient_buffer, skylinevice_prim_keyedtarget_entry as run,
            skylinevice_prim_keyedtarget_retire as retire, BUFFER_ENTRY};
        use crate::startup_prim_texfamily as tex;
        use std::sync::atomic::{AtomicUsize, Ordering};
        const PE: usize = 0x10000;
        static CURSOR: AtomicUsize = AtomicUsize::new(0);
        static LIMIT: AtomicUsize = AtomicUsize::new(0);
        extern "sysv64" fn bump(_this: usize, size: usize, align: usize) -> usize {
            let a = (CURSOR.load(Ordering::Relaxed) + align.max(1) - 1) & !(align.max(1) - 1);
            assert!(a + size <= LIMIT.load(Ordering::Relaxed), "fixture guest heap exhausted");
            CURSOR.store(a + size, Ordering::Relaxed);
            a
        }
        fn put<T>(addr: usize, value: T) { unsafe { (addr as *mut T).write_unaligned(value) } }
        fn get<T: Copy>(addr: usize) -> T { unsafe { (addr as *const T).read_unaligned() } }
        let g = |elf: usize| image + PE + elf;
        let heap: &'static mut [u8] = Box::leak(vec![0u8; 0x400_0000].into_boxed_slice());
        CURSOR.store(heap.as_mut_ptr() as usize, Ordering::Relaxed);
        LIMIT.store(heap.as_mut_ptr() as usize + heap.len(), Ordering::Relaxed);
        let vt: &'static mut [usize; 1] = Box::leak(Box::new([bump as usize]));
        let obj: &'static mut [usize; 1] = Box::leak(Box::new([vt.as_ptr() as usize]));
        put(g(0x0e79_11a8), obj.as_ptr() as usize);
        for (code, bits) in [(0x47usize, 4u32), (0x39, 16), (0x11, 64)] {
            put(g(0x09e8_dc40 + 4 * (code - 1)), bits);
        }
        put(image + 0x0e39_4158, 1u8);
        // --- shared format table, features and extent math (corrected multiplier 264).
        assert_eq!([16u16, 22, 32].map(bc_root_side), [4224, 5808, 8448]);
        assert_eq!(bc_root_side(8), 2112); // the discarded multiplier of 8 would have given 128.
        assert_ne!(8u16 * 16, bc_root_side(16));
        assert_eq!(bc_blocks(4224, 4224), (1056, 1056));
        assert_eq!(bc_blocks(5808, 5808), (1452, 1452));
        assert_eq!(bc_chain_blocks(5, 3, 3, 1), Some(2 * 1 + 1 + 1)); // 5x3 -> 2x1 blocks, 2x1 -> 1, 1x1 -> 1
        let mapped = crate::vk_formats::engine_format_to_vk(0x47, 0).unwrap();
        assert_eq!((mapped.format, mapped.bytes_per_block, mapped.block_extent.width), (vk::Format::BC1_RGBA_UNORM_BLOCK, 8, 4));
        let (instance_bc, supported) = with_startup_device(|instance, physical, _| unsafe {
            let features = instance.get_physical_device_features(physical);
            let props = instance.get_physical_device_format_properties(physical, mapped.format).optimal_tiling_features;
            Ok((features.texture_compression_bc, props))
        }).unwrap();
        assert_ne!(instance_bc, 0, "device lacks textureCompressionBC");
        mapped.check_optimal_features(supported, vk::ImageUsageFlags::SAMPLED | vk::ImageUsageFlags::TRANSFER_DST, vk::FormatFeatureFlags::empty()).unwrap();
        println!("BC1_RGBA_UNORM_BLOCK features {supported:?}");

        // --- three BC roots through the generic texfamily owner (patched shim admits 0x47).
        let clear = [0u8; 16];
        let mut roots = Vec::new();
        for (which, (preset, caller)) in [(16u16, 0x0643_e152usize), (22, 0x0643_e189), (32, 0x0643_e1c0)].into_iter().enumerate() {
            let side = bc_root_side(preset);
            let mut desc = [0u8; 14];
            desc[0..2].copy_from_slice(&side.to_le_bytes());
            desc[2..4].copy_from_slice(&side.to_le_bytes());
            desc[4] = 1; desc[6] = 1; desc[7] = 0x47; desc[8] = 0xff; desc[10] = 1;
            let mut frame = [0u64; 64];
            frame[3] = 0x108;
            frame[5] = desc.as_ptr() as u64;
            frame[6] = 1;
            frame[29] = g(caller) as u64;
            frame[30] = clear.as_ptr() as u64;
            let status = unsafe { tex::skylinevice_prim_texfamily(image, frame.as_mut_ptr(), 5) };
            assert_eq!(status, tex::DONE, "texfamily did not admit BC1 root {which}");
            let backing = frame[8] as usize;
            put(g(BC_CELLS[which] - 0), backing);
            let blocks = bc_chain_blocks(u32::from(side), u32::from(side), 1, 1).unwrap();
            assert_eq!(get::<u32>(backing + 8) as u64, blocks, "stock element count is the block count");
            assert_eq!(get::<u16>(backing + 12) & 0xfff, 8, "bytes/element is the 8-byte BC1 block");
            assert_eq!(get::<u64>(backing + 24), 0, "no console data pointer");
            let root = terrain_bc_root(image, which).unwrap().expect("BC root registry");
            assert_eq!((root.format, root.extent.width, root.extent.height, root.blocks),
                (vk::Format::BC1_RGBA_UNORM_BLOCK, u32::from(side), u32::from(side), blocks));
            roots.push(root);
        }
        assert!(roots[0].image != roots[1].image && roots[1].image != roots[2].image);
        // Block-exact transfer round trip on the largest-first root (4224^2): upload then read back.
        let root = &roots[0];
        let side = root.extent.width;
        let size = u64::from(bc_blocks(side, side).0) * u64::from(bc_blocks(side, side).1) * 8;
        let pattern: Vec<u8> = (0..size).map(|i| (i.wrapping_mul(2654435761) >> 7) as u8).collect();
        let readback = with_startup_device(|instance, physical, device| unsafe {
            let family = instance.get_physical_device_queue_family_properties(physical).iter()
                .position(|f| f.queue_flags.contains(vk::QueueFlags::GRAPHICS)).context("queue")? as u32;
            let queue = device.get_device_queue(family, 0);
            let pool = device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(family), None)?;
            let mem = instance.get_physical_device_memory_properties(physical);
            let host = |buffer: vk::Buffer| -> Result<vk::DeviceMemory> {
                let req = device.get_buffer_memory_requirements(buffer);
                let index = (0..mem.memory_type_count).find(|&i| req.memory_type_bits & (1 << i) != 0
                    && mem.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::HOST_VISIBLE | vk::MemoryPropertyFlags::HOST_COHERENT)).context("host memory")?;
                let memory = device.allocate_memory(&vk::MemoryAllocateInfo::default().allocation_size(req.size).memory_type_index(index), None)?;
                device.bind_buffer_memory(buffer, memory, 0)?;
                Ok(memory)
            };
            let make = |usage| device.create_buffer(&vk::BufferCreateInfo::default().size(size).usage(usage), None);
            let (up, down) = (make(vk::BufferUsageFlags::TRANSFER_SRC)?, make(vk::BufferUsageFlags::TRANSFER_DST)?);
            let (up_mem, down_mem) = (host(up)?, host(down)?);
            let map = device.map_memory(up_mem, 0, size, vk::MemoryMapFlags::empty())?;
            std::ptr::copy_nonoverlapping(pattern.as_ptr(), map.cast::<u8>(), size as usize);
            device.unmap_memory(up_mem);
            let cmd = device.allocate_command_buffers(&vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1))?[0];
            device.begin_command_buffer(cmd, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            let range = vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1);
            let barrier = |old, new, src, dst| vk::ImageMemoryBarrier::default().old_layout(old).new_layout(new)
                .src_access_mask(src).dst_access_mask(dst).image(root.image).subresource_range(range);
            let stage = vk::PipelineStageFlags::TRANSFER;
            device.cmd_pipeline_barrier(cmd, vk::PipelineStageFlags::TOP_OF_PIPE, stage, vk::DependencyFlags::empty(), &[], &[],
                &[barrier(vk::ImageLayout::UNDEFINED, vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::AccessFlags::empty(), vk::AccessFlags::TRANSFER_WRITE)]);
            let copy = bc_buffer_image_copy(0, 0, side, side);
            assert_eq!((copy.buffer_row_length, copy.buffer_image_height), (side, side));
            device.cmd_copy_buffer_to_image(cmd, up, root.image, vk::ImageLayout::TRANSFER_DST_OPTIMAL, &[copy]);
            device.cmd_pipeline_barrier(cmd, stage, stage, vk::DependencyFlags::empty(), &[], &[],
                &[barrier(vk::ImageLayout::TRANSFER_DST_OPTIMAL, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, vk::AccessFlags::TRANSFER_WRITE, vk::AccessFlags::TRANSFER_READ)]);
            device.cmd_copy_image_to_buffer(cmd, root.image, vk::ImageLayout::TRANSFER_SRC_OPTIMAL, down, &[copy]);
            device.end_command_buffer(cmd)?;
            let fence = device.create_fence(&vk::FenceCreateInfo::default(), None)?;
            device.queue_submit(queue, &[vk::SubmitInfo::default().command_buffers(&[cmd])], fence)?;
            device.wait_for_fences(&[fence], true, 30_000_000_000)?;
            let map = device.map_memory(down_mem, 0, size, vk::MemoryMapFlags::empty())?;
            let out = std::slice::from_raw_parts(map.cast::<u8>(), size as usize).to_vec();
            device.unmap_memory(down_mem);
            device.destroy_fence(fence, None);
            device.destroy_command_pool(pool, None);
            for (b, m) in [(up, up_mem), (down, down_mem)] { device.destroy_buffer(b, None); device.free_memory(m, None); }
            Ok(out)
        }).unwrap();
        assert!(readback == pattern, "BC1 block round trip changed bytes");
        println!("BC roots {:?}: 3 native BC1 images, block count == stock element count, 4224^2 block upload/readback exact", roots.iter().map(|r| r.extent.width).collect::<Vec<_>>());

        // --- paged image: R16_UINT 256^2, 6 mips, per-mip views.
        let (side, mips) = (256u16, 6u8);
        let mut desc = [0u8; 14];
        desc[0..2].copy_from_slice(&side.to_le_bytes());
        desc[2..4].copy_from_slice(&side.to_le_bytes());
        desc[4] = 1; desc[6] = 1; desc[7] = 0x39; desc[8] = 0xff; desc[10] = mips; desc[13] = 0x10;
        let mut frame = [0u64; 64];
        frame[2] = 0x88; frame[5] = desc.as_ptr() as u64; frame[6] = 1; frame[7] = 2;
        frame[26] = g(0x03de_b27e) as u64;
        frame[28] = clear.as_ptr() as u64;
        assert_eq!(unsafe { tex::skylinevice_prim_texfamily(image, frame.as_mut_ptr(), 6) }, tex::DONE);
        let backing = frame[8] as usize;
        let owner = bump(0, 0x80, 16);
        put(owner + 8, backing);
        let vector = bump(0, 8 * usize::from(mips), 16);
        put(owner + 0x48, vector);
        let _ = (owner, vector);
        for mip in 0..u32::from(mips) {
            let request = bump(0, 28, 8);
            let req = tex::ViewReq { w0: 0, first_mip: mip, mips: 1, first_layer: 0, layers: 1, w5: 0, b24: 0, ty: 0, fmt: 0 };
            unsafe { tex::write_req(request, &req) };
            let mut frame = [0u64; 64];
            frame[4] = backing as u64; frame[5] = request as u64;
            frame[26] = g(0x01bc_86a9) as u64;
            assert_eq!(unsafe { tex::skylinevice_prim_texfamily(image, frame.as_mut_ptr(), 1) }, tex::DONE);
            put(vector + 8 * mip as usize, frame[8] as usize);
        }
        put(g(PAGED_OWNER_CELL), owner);
        put(g(PAGED_SIDE_CELL), u32::from(side));
        put(g(PAGED_MIPS_CELL), u32::from(mips));
        let paged = terrain_paged_image(image).unwrap().expect("paged image");
        assert_eq!((paged.side, paged.mips, paged.mip_views.len()), (256, 6, 6));
        let mut distinct = paged.mip_views.clone();
        distinct.sort_by_key(|v| ash::vk::Handle::as_raw(*v));
        distinct.dedup();
        assert_eq!(distinct.len(), 6, "one native view per mip");
        put(g(PAGED_MIPS_CELL), 5u32);
        assert!(terrain_paged_image(image).is_err(), "bookkeeping mismatch must not resolve");
        put(g(PAGED_MIPS_CELL), u32::from(mips));
        println!("paged image: R16_UINT 256^2, {} mips, {} per-mip views through the texfamily registry", paged.mips, paged.mip_views.len());

        // --- page table: keyed buffer owner + raw-view root resolver.
        const KEY: usize = 0x230022;
        let (mut table, mut node) = ([0u64; 16], [0u64; 6]);
        let b = table.as_mut_ptr() as usize;
        put(b + 0x12, 9u16); put(b + 0x30, node.as_mut_ptr() as usize + 0x18);
        put(node.as_mut_ptr() as usize + 0x10, b); put(node.as_mut_ptr() as usize + 0x18, 2usize);
        put(node.as_mut_ptr() as usize + 0x20, 0x22u32); put(node.as_mut_ptr() as usize + 0x24, 0x23u32);
        put(b + 8, 393216u32); put(b + 0x0c, 1u16); put(b + 0x0e, 0x88u16); put(b + 0x10, (0x3eu16 << 7) | 1);
        static STOCK_TABLE: AtomicUsize = AtomicUsize::new(0);
        STOCK_TABLE.store(b, Ordering::Relaxed);
        unsafe extern "sysv64" fn stock(_: u32, _: u32, _: u32, _: u32, _: u32, _: u32, _: u64) -> usize { STOCK_TABLE.load(Ordering::Relaxed) }
        let mut spill = [0usize; 32];
        for (off, value) in [(0x10, 0xff), (0x18, 0x88), (0x20, KEY), (0x28, 393216), (0x30, 1), (0x38, 0x3e), (0xd0, g(0x0643_e255))] {
            spill[off / 8] = value;
        }
        assert_eq!(unsafe { run(image, BUFFER_ENTRY, spill.as_mut_ptr() as usize, stock as *const () as usize, 0) }, 1);
        put(g(PAGE_ROOT_CELL), b);
        let claimed = terrain_page_root(image, b).expect("page-table root claimed");
        assert_eq!((claimed.base, claimed.size), (0, 393216));
        assert_eq!(terrain_page_root(image, b + 8).map(|_| ()), None, "foreign root is not claimed");
        put(g(PAGED_MIPS_CELL), 5u32);
        assert!(terrain_page_root(image, b).is_none(), "page-table bytes must equal side*side*mips");
        put(g(PAGED_MIPS_CELL), u32::from(mips));
        let (range, lease) = terrain_page_table(image).unwrap().unwrap();
        assert_eq!((range.offset, range.range), (0, 393216));
        register_terrain_root_resolver().unwrap();
        register_terrain_root_resolver().unwrap();
        assert!(retire(image, b)); // root retired: the alias route stops resolving...
        assert!(terrain_page_root(image, b).is_none());
        assert!(acquire_transient_buffer(image, b, 0x22).is_err());
        drop(lease); // ...and the in-flight lease is the only thing keeping the VkBuffer alive.
        drop(claimed);
        println!("page table: 393216-byte storage-buffer range claimed by the raw-view resolver, generation-exact, lease outlives retirement");

        // --- atlas + alias, retired alias-first.
        let (mut backing, mut anode, mut alias) = ([0u64; 16], [0u64; 6], [0u64; 4]);
        let ab = backing.as_mut_ptr() as usize;
        put(ab + 0x12, 7u16); put(ab + 0x30, anode.as_mut_ptr() as usize + 0x18);
        put(anode.as_mut_ptr() as usize + 0x10, ab); put(anode.as_mut_ptr() as usize + 0x18, 2usize);
        put(anode.as_mut_ptr() as usize + 0x20, 0x22u32); put(anode.as_mut_ptr() as usize + 0x24, 0x23u32);
        put(ab + 0x0e, 0x1a8u16); put(ab + 0x10, 0x0981u16); put(ab + 0x38, ATLAS_DESC);
        let record = alias.as_mut_ptr() as usize;
        put(record + 8, ab);
        let table_ptr = [record];
        put(g(ATLAS_CELL), ab);
        put(g(ATLAS_ALIAS_LEN), 1u32);
        put(g(ATLAS_ALIAS_PTR), table_ptr.as_ptr() as usize);
        put(g(ATLAS_ALIAS_LEN), 2u32);
        assert_eq!(skylinevice_row181_rest_atlas(image), 2, "two alias entries are not the proven shape");
        put(g(ATLAS_ALIAS_LEN), 1u32);
        put(ab + 0x10, 0x0981u16 + 2);
        assert_eq!(skylinevice_row181_rest_atlas(image), 2, "foreign backing kind");
        put(ab + 0x10, 0x0981u16);
        assert_eq!(skylinevice_row181_rest_atlas(image), 1);
        assert_eq!(skylinevice_row181_rest_atlas(image), 1);
        let lease = terrain_atlas(image).unwrap().unwrap();
        assert!(lease.alias_view.is_some() && lease.views.sampled.is_some() && lease.views.attachment.is_some());
        let handle = unsafe { acquire_transient_texture(image as *const u8, ab, 0x23) }.unwrap();
        assert_ne!(handle.image, vk::Image::null());
        assert!(unsafe { acquire_transient_texture(image as *const u8, ab, 0x24) }.is_err());
        assert_eq!(skylinevice_row181_rest_atlas_retire(image), 0);
        assert!(terrain_atlas(image).unwrap().is_none());
        assert!(unsafe { acquire_transient_texture(image as *const u8, ab, 0x23) }.is_err());
        assert_eq!(skylinevice_row181_rest_atlas_retire(image), 0); // idempotent
        println!("atlas 330x330 R32G32_UINT: published on 22..=23 with mip-0 alias, alias retired before root, stale generation refused");
        assert!(retire_terrain_pages() == false);
    }
'''


ARCHIVE_FIXTURE = r'''
    pub(crate) fn keyed_terrain_fixture(image: usize) {
        use ash::vk;
        use crate::startup_prim_keyedtarget::{acquire_transient_buffer, skylinevice_prim_keyedtarget_entry as run,
            skylinevice_prim_keyedtarget_retire as retire, BUFFER_ENTRY, TEXTURE_ENTRY};
        use crate::startup_output::startup_transient_transition::acquire_transient_texture;
        use std::cell::Cell;
        thread_local! { static STOCK: Cell<usize> = const { Cell::new(0) }; }
        const KEY: usize = 0x230022;
        const DESC: [u8; 14] = [0x28, 5, 0x28, 5, 1, 0, 1, 0x1c, 0xff, 0, 1, 0, 0, 0];
        unsafe extern "sysv64" fn stock_texture(key: u32, prev: usize, desc: usize, clear: usize,
            r8: u32, r9: u32, usage: u64, arg1: u64, arg2: u64) -> usize {
            assert_eq!((key as usize, prev, r8, r9, usage, arg1, arg2), (KEY, 0, 1, 0, 0x28, 0, 0));
            assert_eq!(unsafe { (desc as *const [u8; 14]).read_unaligned() }, DESC);
            assert_eq!(unsafe { (clear as *const [f32; 4]).read_unaligned() }, [1.0, 0.0, 1.0, 1.0]);
            STOCK.get()
        }
        unsafe extern "sysv64" fn stock_buffer(key: u32, count: u32, stride: u32, format: u32,
            usage: u32, override_format: u32, prev: u64) -> usize {
            assert_eq!((key as usize, count, stride, format, usage, override_format, prev), (KEY, 393216, 1, 0x3e, 0x88, 0xff, 0));
            STOCK.get()
        }
        fn write<T>(base: usize, offset: usize, value: T) {
            unsafe { ((base + offset) as *mut T).write_unaligned(value) }
        }
        fn planner(backing: usize, node: usize, id: u16) {
            write(backing, 0x12, id);
            write(backing, 0x30, node + 0x18);
            write(node, 0x10, backing);
            write(node, 0x18, 2usize);
            write(node, 0x20, 0x22u32);
            write(node, 0x24, 0x23u32);
        }
        write(image, 0x0e39_4158, 1u8); // Existing acquire_transient_texture's PE mode cell.
        let clear = [1.0f32, 0.0, 1.0, 1.0];
        for (i, caller) in [0x0643_dc27, 0x0643_dc5c, 0x0643_dc91].into_iter().enumerate() {
            let (mut backing, mut node, mut wrapper) = ([0u64; 16], [0u64; 6], [0u64; 4]);
            let b = backing.as_mut_ptr() as usize;
            let w = wrapper.as_mut_ptr() as usize;
            planner(b, node.as_mut_ptr() as usize, (i + 1) as u16);
            write(b, 0x0e, 0x28u16);
            write(b, 0x10, 0x0981u16);
            write(b, 0x38, DESC);
            write(w, 8, b);
            write(w, 0x13, 0x1cu8);
            STOCK.set(w);
            let mut spill = [0usize; 32];
            for (off, value) in [(0x18, 1), (0x20, KEY), (0x30, DESC.as_ptr() as usize),
                (0x38, clear.as_ptr() as usize), (0xd0, image + 0x10000 + caller), (0xd8, 0x28)] {
                spill[off / 8] = value;
            }
            assert_eq!(unsafe { run(image, TEXTURE_ENTRY, spill.as_mut_ptr() as usize, stock_texture as *const () as usize, 0) }, 1);
            assert_eq!(spill[0x40 / 8], w);
            let handle = unsafe { acquire_transient_texture(image as *const u8, b, 0x22) }.unwrap();
            assert_ne!(handle.image, vk::Image::null());
            assert!(handle.views.sampled.is_some() && handle.views.attachment.is_some());
            assert!(unsafe { acquire_transient_texture(image as *const u8, b, 0x24) }.is_err());
            assert!(retire(image, b));
        }
        let (mut backing, mut node) = ([0u64; 16], [0u64; 6]);
        let b = backing.as_mut_ptr() as usize;
        planner(b, node.as_mut_ptr() as usize, 4);
        write(b, 8, 393216u32);
        write(b, 0x0c, 1u16);
        write(b, 0x0e, 0x88u16);
        write(b, 0x10, (0x3eu16 << 7) | 1);
        STOCK.set(b);
        let mut spill = [0usize; 32];
        for (off, value) in [(0x10, 0xff), (0x18, 0x88), (0x20, KEY), (0x28, 393216), (0x30, 1),
            (0x38, 0x3e), (0xd0, image + 0x10000 + 0x0643_e255)] {
            spill[off / 8] = value;
        }
        assert_eq!(unsafe { run(image, BUFFER_ENTRY, spill.as_mut_ptr() as usize, stock_buffer as *const () as usize, 0) }, 1);
        assert_eq!(spill[0x40 / 8], b);
        let handle = acquire_transient_buffer(image, b, 0x23).unwrap();
        assert_eq!((handle.engine_format, handle.stride, handle.range().range), (0x3e, 1, 393216));
        assert!(acquire_transient_buffer(image, b, 0x21).is_err());
        assert!(retire(image, b));
        assert!(acquire_transient_buffer(image, b, 0x23).is_err());
        println!("Vulkan keyed terrain: three 1320x1320 attachments and 393216 one-byte entries (synthetic planner nodes)");
    }

    pub(crate) fn terrain_archive_fixture(image: usize, path: &std::ffi::OsStr) {
        use crate::startup_effect_db::{decode_mode_one, MountedMember};
        use std::io::{Read, Seek, SeekFrom};
        let mut archive = std::fs::File::open(path).unwrap();
        archive.seek(SeekFrom::Start(0x40000)).unwrap();
        let mut bytes = vec![0; 244_321_727];
        archive.read_exact(&mut bytes).unwrap();
        let member = "platform:/shaders/v2/fxdb/sga_ps5_final.fxdb";
        let catalog = Arc::new(decode_mode_one(MountedMember {
            expected_path: member, opened_path: member, logical_len: bytes.len(), extended_stages: false,
        }, bytes).unwrap());
        let readiness = Arc::new(EffectReadiness::build_for_effect(catalog, false, TERRAIN_EFFECT).unwrap());
        let terrain = TerrainEffect::from_readiness(readiness).unwrap();
        assert!(!terrain.empty);
        assert_ne!(terrain.selectors, [255, 255]);
        let selectors = terrain.selectors;
        TERRAIN_EFFECTS.lock().unwrap().insert(image, terrain);
        let selector_addr = (image + SHIFT + TERRAIN_SELECTORS) as *mut u8;
        unsafe { selector_addr.write(selectors[0]); }
        assert_eq!(skylinevice_row181_rest_terrain_selectors(image), 0x10000 | u32::from(u16::from_le_bytes(selectors)));
        let mut input = [0u8; 32];
        input[0x10..0x15].copy_from_slice(&[0x3f, 0x2a, 0xf0, 0x3b, 0xc6]);
        input[0x17..0x1a].fill(0x1c);
        let prepare = |d: &[u8; 32]| unsafe { skylinevice_row181_rest_terrain_warmup(image, d.as_ptr() as usize) };
        let mut bad = input;
        bad[0x19] = 0xff;
        assert_eq!(prepare(&bad), 2);
        assert!(terrain_warmup(image).unwrap().is_none());
        assert_eq!(prepare(&input), 1);
        let (_, recipe) = terrain_warmup(image).unwrap().unwrap();
        assert_eq!((recipe.color_state_id, recipe.depth_state_id, recipe.raster_state_id), (0x2a3f, 0x3bf0, 0xc6));
        assert_eq!(recipe.topology, 0x11);
        for (elf, expected) in [(TERRAIN_EFFECT_CELL, 0), (TERRAIN_RECIPE_CELL, 0)] {
            assert_eq!(unsafe { guest::<usize>(image, elf) }, expected);
        }
        assert_eq!(unsafe { skylinevice_row181_rest_terrain_lookup(image, 0, image + SHIFT + TERRAIN_LITERAL, 0) }, 2);
        TERRAIN_EFFECTS.lock().unwrap().remove(&image);
        println!("Retail FXDB terrain selection {:?}, indexed pass {}, recipe {:?}", selectors, recipe.pass, recipe);
    }
'''


def bc_texfamily(text):
    """The integration patch for startup_prim_texfamily.rs (target/wk-row181-terrain3/texfamily-bc.patch)."""
    nl = "\r\n" if "\r\n" in text else "\n"
    if "0x47, 0x55" in text:
        assert text.count("fn is_block_compressed(fmt: u8)") == 1
        assert text.count(".max(1).div_ceil(block)") == 2
        return text  # Test the integrated implementation instead of overlaying it.
    old = "0x55, 0x56, 0x57, 0x5b, 0x73, 0x76, 0x7f];"
    assert text.count(old) == 1 and "0x47, 0x55" not in text, "texfamily already admits BC or changed"
    text = text.replace(old, "0x47, 0x55, 0x56, 0x57, 0x5b, 0x73, 0x76, 0x7f];")
    anchor = "/// Texel count of the linear mip chain"
    helper = nl.join(("/// BC formats whose title element is one 4x4 block (09E8DC40 entry 4 or 8 => 8 or 16 bytes).",
        "fn is_block_compressed(fmt: u8) -> bool {",
        "    matches!(fmt, 0x47 | 0x48 | 0x4a | 0x4b | 0x4d | 0x4e | 0x50 | 0x51 | 0x53 | 0x54 | 0x5f | 0x60 | 0x62 | 0x63)",
        "}", "", ""))
    assert text.count(anchor) == 1
    text = text.replace(anchor, helper + anchor)
    loop = nl.join(("    let mut total = 0u64;", "    for m in 0..d.mips as u32 {",
        "        let w = (d.w as u64 >> m).max(1);", "        let h = (d.h as u64 >> m).max(1);"))
    assert text.count(loop) == 1, "linear_elements changed"
    return text.replace(loop, nl.join(("    let mut total = 0u64;",
        "    let block = if is_block_compressed(d.fmt) { 4 } else { 1 };", "    for m in 0..d.mips as u32 {",
        "        let w = (d.w as u64 >> m).max(1).div_ceil(block);", "        let h = (d.h as u64 >> m).max(1).div_ceil(block);")))


def vulkan_fixture():
    source = ROOT / "crates/skylinevice-arena-host/src"
    work = ROOT / "target/wk-row181-terrain3/fixture"
    shutil.copytree(source, work, dirs_exist_ok=True)
    family = work / "prim/startup_prim_texfamily.rs"
    patched = bc_texfamily(family.read_text(encoding="utf-8"))
    family.write_text(patched, encoding="utf-8")
    fixture_lib = work / "lib.rs"
    if "mod startup_row181_rest;" not in fixture_lib.read_text(encoding="utf-8"):
        with fixture_lib.open("a", encoding="utf-8") as file:
            file.write("\nmod startup_row181_rest;\n")
    release = ROOT / "target/arena-host/release"
    fp, deps = release / ".fingerprint", release / "deps"
    for fingerprint in sorted(fp.glob("skylinevice-arena-host-*/lib-*.json"), key=lambda p: p.stat().st_mtime, reverse=True):
        args = []
        for _, name, _, digest in json.loads(fingerprint.read_text())["deps"]:
            matches = [p for p in fp.glob("*/lib-" + name) if p.read_text() == digest.to_bytes(8, "little").hex()]
            if not matches:
                break
            library = deps / (f"lib{name}-" + matches[0].parent.name.rsplit("-", 1)[1] + ".rlib")
            if not library.exists():
                break
            args.extend(("--extern", f"{name}={library}"))
        else:
            break
    else:
        raise RuntimeError("could not resolve pinned Rust dependencies")
    native = [f"-Lnative={p.parent}" for name in ("SDL3-static.lib", "gdeflate.lib") for p in release.glob(f"build/**/{name}")]
    exe = work / "water-vulkan-fixture.exe"
    env = dict(os.environ, CARGO_MANIFEST_DIR=str(source.parent), VK_LOADER_LAYERS_DISABLE="~implicit~")
    rustc = ["rustc", "--edition=2024", "-Awarnings", "-Cpanic=abort", f"-Ldependency={deps}", *args, *native]
    dll = work / "skylinevice_arena.dll"
    subprocess.run([*rustc, "--crate-type=cdylib", str(work / "lib.rs"), "-o", str(dll)], check=True, env=env)
    with (work / "sched/startup_row181_rest.rs").open("a", encoding="utf-8") as file:
        file.write(ARCHIVE_FIXTURE)
        file.write(T3_FIXTURE)
    with (work / "lib.rs").open("a", encoding="utf-8") as file:
        file.write("\nfn main() {\n" + RUST_FIXTURE + "\n}\n")
    subprocess.run([*rustc, str(work / "lib.rs"), "-o", str(exe)], check=True, env=env)
    subprocess.run([str(exe)], check=True, env=env, timeout=90)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--elf", type=Path, default=ROOT / "_decomp/ps5-retail/eboot.elf")
    parser.add_argument("--pe", type=Path, default=ROOT / "target/ps5-boot-current/retail.exe")
    parser.add_argument("--vulkan", action="store_true", help="also build and run the real renderer fixture")
    args = parser.parse_args()
    run(*readers(args.elf.read_bytes(), args.pe.read_bytes()))
    if args.vulkan:
        vulkan_fixture()
