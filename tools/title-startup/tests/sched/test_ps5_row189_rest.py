"""Offline row 189 rest preflight, including full attach without title boot."""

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
from pathlib import Path
import subprocess
import sys
import tempfile
import os
import struct

import installers.sched.attach_ps5_row189_rest as edge
from tests.sched.test_ps5_row180_nested_subsurface import readers
from tests.sched.test_ps5_row189_visibility_attachment import SRC, compile_fixture, assemble

ROOT = _SV_ROOT
TOOLS = _SV_START
STOCK = ROOT / 'target/ps5-boot-current/retail.exe'


def preflight():
    elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
    result = None
    for path in (STOCK, ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'):
        pe = path.read_bytes()
        for read in readers(elf, pe):
            for site, want in edge._CHECKS:
                got = read(edge._pe(site), len(want) // 2).hex()
                assert got == want, (path, hex(site), want, got)
            scene, patches, iats = bytearray(), {}, {}
            def patch(site, original, entry, opcode):
                assert site not in patches
                assert read(site, len(original) // 2).hex() == original
                patches[site] = original, entry, opcode
            edge.install_row189_rest(scene, 0x10010000,
                lambda name: iats.setdefault(name, 0x10020000 + 8 * len(iats)), patch, read)
            if result is not None:
                assert result == (scene, iats, patches)
            result = scene, iats, patches
        del pe
    assert result is not None
    scene, iats, patches = result
    windows = sorted((site, site + len(stock) // 2) for site, (stock, _, _) in patches.items())
    assert all(a[1] <= b[0] for a, b in zip(windows, windows[1:]))
    for site, stock, target, uniform, caller in edge._PRODUCERS:
        assert site + 5 + struct.unpack('<i', bytes.fromhex(stock)[1:])[0] == target
        assert patches[edge._pe(site)][2] == b'\xe8'
    for (site, stock), opcode in ((edge._VEHICLE_STATE, b'\xe9'), (edge._VEHICLE_WARMUP, b'\xe8')):
        assert patches[edge._pe(site)][0] == stock and patches[edge._pe(site)][2] == opcode
    assert edge._pe(0x014C9F40) not in patches  # the PMT view call belongs to prim_misc
    assert edge._VEHICLE_WARMUP[0] + 5 + struct.unpack('<i', bytes.fromhex(edge._VEHICLE_WARMUP[1])[1:])[0] == 0x025238A0
    print(f'{len(edge._CHECKS)} windows match ELF and both PEs; {len(patches)} unique cuts, {len(scene)} thunk bytes')
    return result


def combined():
    script = (TOOLS / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    if 'install_row189_rest(' in script:
        print('attach_ps5_arena.py already integrates install_row189_rest')
        # The integrator withholds the two vehicle cuts (round-2 filter); arm them in the scratch copy.
        armed = script.replace('export_iat_rva, row189_round2_retarget, read_instructions)',
                               'export_iat_rva, app_retarget, read_instructions)')
        print('vehicle cuts armed in scratch copy:', armed != script)
        script = armed
    else:
        anchor = 'from installers.sched.attach_ps5_row189_visibility_attachment import ('
        script = script.replace(anchor, 'from installers.sched.attach_ps5_row189_rest import EXPORTS as ROW189_REST, install_row189_rest\n' + anchor, 1)
        script = script.replace('+ ROW189_VFX_VBUFFER + ROW189_VISIBILITY_ATTACHMENT',
                                '+ ROW189_VFX_VBUFFER + ROW189_VISIBILITY_ATTACHMENT + ROW189_REST', 1)
        anchor = '    install_row189_visibility_attachment(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
        assert script.count(anchor) == 1
        script = script.replace(anchor, anchor + '\n    install_row189_rest(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)', 1)
    scratch = ROOT / 'target/wk-r189b'
    scratch.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=scratch) as name:
        stage = Path(name)
        changed, output = stage / "installers/abi/attach_ps5_arena.py", stage / 'retail.exe'
        changed.write_text(script, encoding='utf-8')
        env = os.environ.copy()
        env['PYTHONPATH'] = str(TOOLS)
        subprocess.run([sys.executable, str(changed), str(STOCK), str(output)], cwd=TOOLS, env=env, check=True)
        exe = output.read_bytes()
        for symbol in edge.EXPORTS:
            assert symbol + b'\0' in exe
        _, read = readers((ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes(), exe)
        for site, stock, *_ in edge._PRODUCERS:
            assert read(edge._pe(site), 1) == b'\xe8'
            assert read(edge._pe(site), len(stock) // 2).hex() != stock
        # PMT embedded view: the integrated prim_misc cut owns it, not this module.
        assert read(edge._pe(0x014C9F40), 1) == b'\xe9' and read(edge._pe(0x014C9BB4), 1) == b'\xe9'
        # Vehicle state (JMP window) and warmup (CALL retarget) are patched in the integrated PE.
        assert read(edge._pe(0x03C5CEA3), 1) == b'\xe9' and read(edge._pe(0x03C5CFB2), 1) == b'\xe8'
        assert read(edge._pe(0x03C5CFB2), 5).hex() != 'e8e9688cfe'
        dll = scratch / 'release/skylinevice_arena.dll'
        if dll.exists():
            import re
            imports = subprocess.check_output(['llvm-readobj', '--coff-imports', str(output)], text=True)
            exports = subprocess.check_output(['llvm-readobj', '--coff-exports', str(dll)], text=True)
            required = set(re.findall(r'^\s*Symbol: (skylinevice_\w+)', imports, re.M))
            provided = set(re.findall(r'^\s*Name: (skylinevice_\w+)', exports, re.M))
            assert set(name.decode() for name in edge.EXPORTS) <= required
            mine = set(name.decode() for name in edge.EXPORTS)
            assert mine <= provided, sorted(mine - provided)
            foreign = sorted(required - provided)
            print(f'PE/DLL reader: all {len(mine)} row-189-rest imports are DLL exports; {len(required) - len(foreign)} of {len(required)} skylinevice imports match this scratch DLL'
                  f' ({len(foreign)} belong to concurrent workers whose modules this scratch crate does not mount).')
    print('Full scratch attach succeeded; the four row-189 rest imports are present.')


def fixture_header():
    """Crate-root stand-ins for everything startup_row189_rest.rs imports; the
    real map-state key, format table and buffer allocator are compiled in."""
    atlas = (SRC / 'ui/startup_font_atlas.rs').read_text(encoding='utf-8')
    alloc = atlas[atlas.index('pub(crate) struct OwnedBuffer'):atlas.index('fn atlas_range')]
    states = (SRC / 'sched/startup_map_states.rs').read_text(encoding='utf-8')
    keys = states[states.index('/// Exact engine color key'):states.index('pub(crate) struct MapStates')]
    return f'''\nmod startup_font_atlas {{ use anyhow::{{Context,Result}}; use ash::{{Device,vk}};
    {alloc}
    pub(crate) unsafe fn check(x: &OwnedBuffer, n: usize, byte: u8) -> bool {{
        if x.size != n as u64 || !x.coherent {{ return false; }}
        let Ok(ptr) = (unsafe {{ x.device.map_memory(x.memory,0,vk::WHOLE_SIZE,vk::MemoryMapFlags::empty()) }}) else {{ return false; }};
        let ok = unsafe {{ std::slice::from_raw_parts(ptr.cast::<u8>(),n) }}.iter().all(|&b| b==byte);
        unsafe {{ x.device.unmap_memory(x.memory); }}
        ok
    }}
}}
mod startup_map_states {{ use ash::vk; {keys} }}
#[path = "{(SRC/'sched/startup_row189_rest.rs').as_posix()}"] mod startup_row189_rest;
'''


def exercise_buffers(scene, iats, patches):
    import ctypes as C
    extra = fixture_header() + f'''
#[unsafe(no_mangle)] pub extern "system" fn fixture_buffer(base: usize, cell: usize, n: usize, b: u8, alias: bool) -> bool {{
    let Some(x) = startup_row189_rest::acquire(base,cell) else {{ return false; }};
    x.alias_bytes == alias.then_some(n as u64) && unsafe {{ startup_font_atlas::check(&x.backing,n,b) }}
}}
#[unsafe(no_mangle)] pub extern "system" fn fixture_drop_buffer(base: usize, cell: usize) -> u32 {{
    startup_row189_rest::skylinevice_row189_rest_lifetime(base,cell,1)
}}
'''
    dll = C.WinDLL(str(compile_fixture(extra, tag='row189_buffers_fixture')))
    dll.fixture_buffer.argtypes = [C.c_size_t, C.c_size_t, C.c_size_t, C.c_uint8, C.c_bool]
    dll.fixture_buffer.restype = C.c_bool
    dll.fixture_drop_buffer.argtypes = [C.c_size_t, C.c_size_t]
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    work = 0x10030000
    base = k.VirtualAlloc(None, work + 0x10000, 0x2000, 0x40)
    assert base
    pages = set()

    def put(rva, data):
        data = bytes.fromhex(data) if isinstance(data, str) else bytes(data)
        for page in range(rva & -0x1000, (rva + len(data) + 0xfff) & -0x1000, 0x1000):
            if page not in pages:
                assert k.VirtualAlloc(base + page, 0x1000, 0x1000, 0x40)
                pages.add(page)
        C.memmove(base + rva, data, len(data))

    def run(rva):
        return C.CFUNCTYPE(C.c_uint32)(base + rva)()

    try:
        put(0x10010000, scene)
        for name, addr in iats.items():
            put(addr, struct.pack('<Q', C.cast(getattr(dll, name.decode()), C.c_void_p).value))
        for s, (stock, entry, opcode) in patches.items():
            put(s, assemble(s, (opcode.hex(), entry)).ljust(len(stock)//2, b'\x90'))
        put(edge._pe(0x02c1f370), 'b877000000c3')  # unclaimed original callee
        for index, (site, cell, count, saved, caller) in enumerate((
                (0x0299fc8b, edge.SKY, 15, 0x18, 0x03c56f76),
                (0x03c62835, edge.AMBIENT, 18, 0x10, 0x03c5e8a2))):
            src = edge._pe(site)
            n, byte = count * 16, 0x5a + index
            put(edge._pe(cell), bytes(0x40))
            code = work + index*0x200
            body = assemble(code, '554889e55657',
                '53' if saved == 0x18 else '', '4883e4e04883ec604c8d442418',
                '4881ec' + struct.pack('<I', (n+31)&-32).hex(),
                '4889e7', 'b0'+bytes([byte]).hex(), 'b9'+struct.pack('<I', n).hex(), 'f3aa',
                '49892049c74008'+struct.pack('<I', n).hex(),
                'c5f857c0c4c17811401049c7401d00000000', '4883ec086a00',
                ('488d3d', edge._pe(cell)), 'be'+struct.pack('<I', count).hex(),
                'ba10000000b90100000041b904010000', ('e9', src))
            put(code, body)
            put(src+5, ('488d65e85b5f5ec9c3' if saved == 0x18 else '488d65f05f5ec9c3'))
            for call in (edge._pe(caller) - 5, edge._pe(caller) + 0x5b):
                put(call-4, assemble(call-4, '4883ec28', ('e8', code), '4883c428c3'))
            assert run(edge._pe(caller) + 0x57) == 0x77
        assert run(edge._pe(0x03c56f76)-9) & 0xff == 0  # no renderer: original boolean failure
        assert dll.fixture_init() > 0
        for site, cell, n, byte in ((0x03c56f76, edge.SKY, 0xf0, 0x5a),
                                     (0x03c5e8a2, edge.AMBIENT, 0x120, 0x5b)):
            assert run(edge._pe(site)-9) & 0xff == 1
            assert dll.fixture_buffer(base, cell, n, byte, False)
            shell = base + edge._pe(cell)
            assert C.c_uint32.from_address(shell+8).value == n//16
            assert C.c_uint64.from_address(shell+0x18).value == 0
            assert dll.fixture_drop_buffer(base, cell) == 0
            assert not dll.fixture_buffer(base, cell, n, byte, False)
        root, va = edge._pe(edge.ROOT), edge._pe(0x0d51bd88)
        put(root, bytes(8))
        put(va, bytes(8))
        raw = edge._pe(0x081d80bc)
        code = work + 0x500
        put(code, assemble(code,
            '554889e5565741574881ec18020000',  # preserve Win64 RDI/RSI/R15 and guest RBP
            '488dbd60feffff31c0b980010000f3aa',  # zero the original local source
            '488d8d28feffff488d9560feffff48891148c7410880010000',
            'c5f857c0c5f811411048c7411d00000000',
            '4531ffbf20000000be0c000000ba0100000041b8880000004531c9',
            '4883ec08', ('ff35', root), '41576a2d', ('e9', raw)))
        elf = (ROOT / '_decomp/ps5-retail/eboot.elf').read_bytes()
        original = lambda va, n: elf[va+0x4000:va+0x4000+n]
        # Execute the real root publication and alias argument construction.
        put(raw+5, original(0x081d80c1, 0x081d80ee-0x081d80c1))
        after_alias = edge._pe(0x081d80f3)
        put(after_alias, assemble(after_alias, ('488905', va), '488d65e8415f5f5ec9c3'))
        assert run(code) == 0
        assert C.c_uint64.from_address(base+root).value == C.c_uint64.from_address(base+va).value == 0
        assert dll.fixture_buffer(base, edge.ROOT, 0x180, 0, True)
        assert dll.fixture_drop_buffer(base, edge.ROOT) == 0
        dll.fixture_shutdown()
    finally:
        assert k.VirtualFree(base, 0, 0x8000)
    print('Executed uniform and raw-pair thunks: stock replay, absent renderer, native byte-for-byte host-visible Vulkan upload, alias and retirement.')


def exercise_vehicle(scene, iats, patches):
    """Execute the emitted vehicle-state and vehicle-warmup thunks."""
    import ctypes as C
    extra = fixture_header() + """
#[unsafe(no_mangle)] pub extern "system" fn fixture_state_direct(image: usize, id: u32, frame: usize) -> u32 {
    unsafe { startup_row189_rest::skylinevice_row189_rest_vehicle_state(image, id, frame) }
}
#[unsafe(no_mangle)] pub extern "system" fn fixture_warmup_direct(image: usize, spill: usize, frame: usize) -> u64 {
    unsafe { startup_row189_rest::skylinevice_row189_rest_vehicle_warmup(image, 0x03c5cfb2, spill, frame) }
}
#[unsafe(no_mangle)] pub extern "system" fn fixture_vehicle(image: usize, field: u32) -> u64 {
    let Some(c) = startup_row189_rest::vehicle_configuration(image) else { return u64::MAX; };
    match field {
        0 => c.pass as u64, 1 => c.stage_mask as u64, 2 => c.color_state_id as u64, 3 => c.depth_state_id as u64,
        4 => c.raster_state_id as u64, 5 => c.color_format.format.as_raw() as u64, 6 => c.depth_format.format.as_raw() as u64,
        7 => c.blend.blend_enable as u64, 8 => c.blend.color_blend_op.as_raw() as u64, 9 => c.blend.alpha_blend_op.as_raw() as u64,
        10 => c.blend.src_color_blend_factor.as_raw() as u64, 11 => c.blend.dst_color_blend_factor.as_raw() as u64,
        12 => c.blend.color_write_mask.as_raw() as u64, 13 => c.generation,
        14 => c.depth_stencil.state(0).map(|d| (d.depth_test_enable as u64) | (d.depth_write_enable as u64) << 1 | (d.depth_compare_op.as_raw() as u64) << 8).unwrap_or(u64::MAX),
        15 => c.raster_key.iter().fold(0u64, |a, b| a.wrapping_mul(131).wrapping_add(*b as u64)),
        _ => u64::MAX,
    }
}
#[unsafe(no_mangle)] pub extern "system" fn fixture_retire() -> bool { startup_row189_rest::retire_device() }
"""
    dll = C.WinDLL(str(compile_fixture(extra, tag='row189_vehicle_fixture')))
    for name, args, res in (('state_direct', [C.c_size_t, C.c_uint32, C.c_size_t], C.c_uint32),
                            ('warmup_direct', [C.c_size_t] * 3, C.c_uint64),
                            ('vehicle', [C.c_size_t, C.c_uint32], C.c_uint64), ('retire', [], C.c_bool)):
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

    def q(rva, n):
        return struct.pack('<Q', n)

    pe = edge._pe
    try:
        put(0x10010000, scene)
        for name, addr in iats.items():
            put(addr, struct.pack('<Q', C.cast(getattr(dll, name.decode()), C.c_void_p).value))
        for s, (stock, entry, opcode) in patches.items():
            put(s, assemble(s, (opcode.hex(), entry)).ljust(len(stock)//2, b'\x90'))

        # The vehicle cuts are inert unless opted in with the reader guard installed
        # (startup_row189_readers.rs): stand a patched gate window into the image.
        os.environ['SKYLINEVICE_ROW189_VEHICLE_CUTS'] = '1'
        put(pe(0x03257B2E), 'e900000000')
        absolute = lambda rva: base + rva
        # ---- vehicle color state (03C5CEA3) and warmup (03C5CFB2) ----------
        state_site, warm_site = pe(0x03C5CEA3), pe(0x03C5CFB2)
        pass_g, state_g, depth_g, raster_g, fxdb = (pe(0x0aae2448), pe(0x0aae244c), pe(0x0e7bb7c0), pe(0x0e7691c6), pe(0x0e3f2000))
        PASS, ID, DEPTH, RASTER = 0x3b, 0x42, 0x0007, 0x05
        put(pass_g, struct.pack('<I', PASS)); put(state_g, bytes(2)); put(depth_g, struct.pack('<H', DEPTH))
        put(raster_g, bytes([RASTER])); put(fxdb, bytes(4))
        keys, attach, states = data + 0x400, data + 0x500, data + 0x520
        put(keys, edge._VEHICLE_KEY)
        put(attach, bytes([0x22, 0, 0, 0, 0, 0, 0, 0, 0x14, 0]))
        put(states, struct.pack('<HHBB', ID, DEPTH, RASTER, 0))
        put(state_site + 7, '4883c4605f5e5dc3')
        state_wrap, warm_wrap = work + 0x400, work + 0x800
        put(state_wrap, assemble(state_wrap, '554889e55657' '4883ec60', '48be' + struct.pack('<Q', absolute(keys)).hex(),
                                 '488d7dacb911000000f3a5', 'b8' + struct.pack('<I', ID).hex(),
                                 '49bb' + struct.pack('<Q', absolute(state_site)).hex(), '41ffe3'))
        put(pe(0x025238A0), 'b866000000c3')  # unclaimed original registration: EAX=0x66
        entry = patches[warm_site][1]
        put(warm_wrap, assemble(warm_wrap, '554889e553' '4883ec58',
                                '48b8' + struct.pack('<Q', absolute(states)).hex() + '488945b0c745b801000000',
                                '48b8' + struct.pack('<Q', absolute(attach)).hex() + '488945c0c745c801000000',
                                '31c0bf' + struct.pack('<I', PASS).hex() + 'beffff0f00488d55c0488d4db041b8ffffffff41b9ffffffff5050',
                                ('e8', entry), '4883c410' '4883c4585b5dc3'))
        reset = lambda fx=0: (put(state_g, bytes(2)), put(fxdb, struct.pack('<I', fx)))
        # No renderer yet: the registration is a stock no-op and nothing is retained.
        reset(); run(state_wrap)
        assert C.c_uint16.from_address(base + state_g).value == ID  # original store replayed
        assert run(warm_wrap) & 0xffffffff == 0x66
        assert dll.fixture_vehicle(base, 0) == 0xffffffffffffffff
        assert dll.fixture_init() > 0  # RTX 5080
        reset(); run(state_wrap)
        assert run(warm_wrap) & 0xffffffff == 0  # native regime skips the stock registration
        want = {0: PASS, 1: 0xfffff, 2: ID, 3: DEPTH, 4: RASTER, 5: 83, 6: 130, 7: 1, 8: 4, 9: 4, 10: 1, 11: 1, 12: 3}
        for field, value in want.items():
            assert dll.fixture_vehicle(base, field) == value, (field, dll.fixture_vehicle(base, field), value)
        assert dll.fixture_vehicle(base, 14) == 0x0700  # depth test/write off, compare ALWAYS
        generation = dll.fixture_vehicle(base, 13)
        # Published stock effects own the registration: original call runs, typed state still retained.
        reset(1); run(state_wrap)
        assert dll.fixture_vehicle(base, 13) == 0xffffffffffffffff  # re-interning starts a new generation
        assert run(warm_wrap) & 0xffffffff == 0x66
        assert dll.fixture_vehicle(base, 13) > generation
        # Direct contract checks (the reject path is a UD2 in the emitted thunk).
        frame = data + 0x1000
        spill = data + 0x800
        reset(); run(state_wrap)
        put(frame - 0x50, q(0, absolute(states)) + struct.pack('<II', 1, 0) + q(0, absolute(attach)) + struct.pack('<II', 1, 0))

        def spill_with(stack0=0, **change):
            regs = dict(r9=0xffffffff, r8=0xffffffff, rdi=PASS, rsi=0xfffff, rdx=absolute(frame) - 0x40, rcx=absolute(frame) - 0x50)
            regs.update(change)
            put(spill, bytes(0x100))
            put(spill + 0xd8, q(0, stack0))
            for off, name in ((0x10, 'r9'), (0x18, 'r8'), (0x20, 'rdi'), (0x28, 'rsi'), (0x30, 'rdx'), (0x38, 'rcx')):
                put(spill + off, q(0, regs[name]))
            return absolute(spill)

        assert dll.fixture_warmup_direct(base, spill_with(), absolute(frame)) == 1
        for name, change in (('pass', dict(rdi=PASS + 1)), ('mask', dict(rsi=0xffff)), ('r8', dict(r8=0)), ('r9', dict(r9=0)),
                             ('attachments', dict(rdx=absolute(frame) - 0x30)), ('states', dict(rcx=absolute(frame) - 0x40))):
            assert dll.fixture_warmup_direct(base, spill_with(**change), absolute(frame)) == 2, name
        assert dll.fixture_warmup_direct(base, spill_with(stack0=1), absolute(frame)) == 2  # stock stack argument changed
        put(states, struct.pack('<HHBB', ID + 1, DEPTH, RASTER, 0))
        assert dll.fixture_warmup_direct(base, spill_with(), absolute(frame)) == 2  # record carries another id
        put(states, struct.pack('<HHBB', ID, DEPTH, RASTER, 0))
        put(attach, bytes([0x22, 0, 0, 0, 0, 0, 0, 0, 0x28, 0]))
        assert dll.fixture_warmup_direct(base, spill_with(), absolute(frame)) == 2  # another depth format
        put(attach, bytes([0x22, 0, 0, 0, 0, 0, 0, 0, 0x14, 0]))
        assert dll.fixture_warmup_direct(base, spill_with(), absolute(frame)) == 1
        bad = bytearray(edge._VEHICLE_KEY); bad[5] ^= 1
        put(keys + 0x100, bytes(bad))
        assert dll.fixture_state_direct(base, ID, absolute(keys + 0x100) + 0x54) == 2
        assert dll.fixture_state_direct(base, 0, absolute(keys) + 0x54) == 2
        assert dll.fixture_state_direct(base, 0x1_0000, absolute(keys) + 0x54) == 2
        assert dll.fixture_retire() is True and dll.fixture_vehicle(base, 13) == 0xffffffffffffffff
        assert dll.fixture_retire() is False
        dll.fixture_shutdown()
    finally:
        assert k.VirtualFree(base, 0, 0x8000)
    print('Executed vehicle-state and vehicle-warmup thunks: stock replay, native publication, '
          'RTX 5080 attachment-format and blend-feature checks, retained generation, contract rejects, retirement.')


if __name__ == '__main__':
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--combined', action='store_true')
    p.add_argument('--bytes-only', action='store_true')
    args = p.parse_args()
    scene, iats, patches = preflight()
    if args.combined:
        combined()
    if not args.bytes_only:
        exercise_buffers(scene, iats, patches)
        exercise_vehicle(scene, iats, patches)
