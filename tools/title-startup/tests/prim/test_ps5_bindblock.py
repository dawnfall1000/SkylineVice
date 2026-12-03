"""PR3: ELF/PE preflight, augmented x64 thunk, RTX compute, and full scratch attach."""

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
import ctypes as C
import mmap
import os
from pathlib import Path
import shutil
import struct
import subprocess
import sys

import installers.prim.attach_ps5_bindblock as bind
import installers.prim.attach_ps5_reader_deferred as incumbent
import tests.prim.test_ps5_reader_deferred as fixture
from tests.prim.test_ps5_prim_typedgrid import elf_bytes, pe_bytes

ROOT = _SV_ROOT
OUT = ROOT / 'target/wk-pr3'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
SHIFT = 0x10000
EXPORTS = bind.EXPORTS + incumbent.EXPORTS
TARGETS = [0x236BE, 0x23B96, 0x23A54, 0x23AE4, 0x2374A, 0x23C01, 0x23F08]


def preflight():
    with (ROOT / '_decomp/ps5-retail/eboot.elf').open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as elf:
        for va, raw in bind.WINDOWS + bind.ANCHORS:
            assert elf_bytes(elf, va, len(raw) // 2).hex() == raw, hex(va)
        table = 0x09D4F178
        assert [table + n for n in struct.unpack('<7i', elf_bytes(elf, table, 28))] == TARGETS
    with (ROOT / 'target/census/deferred-ops.tsv').open(encoding='utf8', newline='') as f:
        inventory = list(csv.DictReader(f, delimiter='\t'))
    assert len({row['op_id'] for row in inventory}) == len(inventory)
    assert all(len(row) == 5 and all(row.values()) for row in inventory)
    assert [(row['op_id'], int(row['handler_elf_va'], 16)) for row in inventory if row['op_id'].isdigit()] == list(zip(map(str, range(7)), TARGETS))
    for path in (BASELINE, ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'):
        with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            def apply(rd):
                scene, patches = bytearray(), []
                count = bind.install_bindblock(scene, 0x20000000, lambda name: 0x30000000 + 8 * EXPORTS.index(name),
                                               lambda *patch: patches.append(patch), rd)
                assert count == len(patches) == 2
                assert {p[0] for p in patches} == {va + SHIFT for va, _ in bind.WINDOWS}
            apply(lambda r, n: pe_bytes(pe, r, n))
            for va, _ in bind.WINDOWS + bind.ANCHORS:
                def corrupt(r, n):
                    buf = pe_bytes(pe, r, n)
                    return bytes([buf[0] ^ 0x80]) + buf[1:] if r == va + SHIFT else buf
                try:
                    apply(corrupt)
                except ValueError:
                    pass
                else:
                    raise AssertionError(f'Corruption accepted: {va:#x}')
    print('ELF and both PEs: 7 table slots, 2 cut windows, 22 anchors; every corrupt check refused', flush=True)


def build_dll():
    # Reuse the incumbent fixture's real renderer, depth-clear root, and
    # FrameCommands lifecycle; append only the separate PR3 probes.
    src = ROOT / 'crates/skylinevice-arena-host/src/prim/startup_bindblock.rs'
    device = ROOT / 'tools/title-startup/fixtures/bindblock_device.rs'
    fixture.OUT = OUT
    fixture.DEPS = OUT / 'release/deps'
    fixture.FIXTURE = fixture.FIXTURE.replace(
        'chokes::startup_reader_deferred::register_recorder(deferred_recorder)?;',
        'chokes::startup_reader_deferred::register_recorder(deferred_recorder)?;\n'
        'startup_bindblock::register_recorder(deferred_recorder)?;') + (
        '\nuse crate::chokes as startup_reader_chokes;\n'
        f'#[path = "{src.as_posix()}"] mod startup_bindblock;\n'
        f'include!("{device.as_posix()}");\n')
    return build_pr3_fixture()


def build_pr3_fixture():
    root = ROOT / 'crates/skylinevice-arena-host'
    src = root / 'src'
    chokes = (src / 'prim/startup_reader_chokes.rs').read_text(encoding='utf8')
    (OUT / 'chokes.rs').write_text(chokes + f'\n#[path = "{(src / "prim/startup_reader_deferred.rs").as_posix()}"]\npub(crate) mod startup_reader_deferred;\n', encoding='utf8')
    test = (root / 'tests/startup_reader_chokes_fixture.rs').read_text(encoding='utf8')
    test = test.replace('../src/prim/startup_reader_chokes.rs', 'chokes.rs')
    (OUT / 'pr3_fixture.rs').write_text(test + f'\n#[path = "{(src.parents[1] / "sv-frame/src/startup_frame_commands.rs").as_posix()}"] mod startup_frame_commands;\n' + fixture.FIXTURE, encoding='utf8')
    deps = fixture.DEPS
    external = []
    for name, pin in [('ash', '1a73d902eb6b27d5'), ('anyhow', 'f75d33db06c286de')]:
        exact = deps / f'lib{name}-{pin}.rlib'
        libs = [exact] if exact.is_file() else list(deps.glob(f'lib{name}-*.rlib'))
        assert len(libs) == 1, libs
        external += ['--extern', f'{name}={libs[0]}']
    dll = OUT / 'pr3_fixture.dll'
    subprocess.run(['rustc', '--edition', '2024', '--crate-type', 'cdylib', '-C', 'opt-level=1',
                    '--cfg', 'reader_chokes_fixture', '--cfg', 'reader_deferred_fixture', str(OUT / 'pr3_fixture.rs'),
                    '-L', f'dependency={deps}', *external, '-o', str(dll)], check=True)
    return dll


def run_thunks(dll_path):
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k.AddVectoredExceptionHandler.argtypes = [C.c_ulong, C.c_void_p]
    k.AddVectoredExceptionHandler.restype = C.c_void_p
    k.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    k.GetProcAddress.argtypes = [C.c_void_p, C.c_char_p]
    k.GetProcAddress.restype = C.c_void_p
    dll = C.CDLL(str(dll_path))
    base = k.VirtualAlloc(None, 0x0A000000, 0x2000, 0x40)
    assert base
    SCENE, IAT, CODE, LAND = 0x09A00000, 0x09B00000, 0x09D00000, 0x09E00000

    def put(rva, data):
        assert k.VirtualAlloc(base + (rva & ~0xFFF), ((rva & 0xFFF) + len(data) + 0xFFF) & ~0xFFF, 0x1000, 0x40)
        C.memmove(base + rva, bytes(data), len(data))

    scene, iats = bytearray(), {}
    for i, name in enumerate(EXPORTS):
        target = k.GetProcAddress(dll._handle, name)
        assert target
        iats[name] = IAT + 8 * i
        put(iats[name], struct.pack('<Q', target))
    for va, raw in bind.WINDOWS + bind.ANCHORS:
        put(SHIFT + va, bytes.fromhex(raw))

    def patch(site, raw, target, opcode):
        put(site, (opcode + struct.pack('<i', target - site - 5)).ljust(len(raw) // 2, b'\x90'))

    assert bind.install_bindblock(scene, SCENE, iats.__getitem__, patch, lambda r, n: C.string_at(base + r, n)) == 2
    put(SCENE, scene)
    put(SHIFT + incumbent.DEFERRED_EXIT, bytes.fromhex('b801000000c3'))
    put(SHIFT + incumbent.DEFERRED + 9, bytes.fromhex('c5f97ec8c3'))
    put(LAND, bytes.fromhex('b802000000c3'))
    traps = []
    veh_t = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_size_t))

    @veh_t
    def veh(info):
        exc, ctx = info[0], info[1]
        if C.c_uint32.from_address(exc).value != 0xC000001D:
            return 0
        ip = C.c_uint64.from_address(ctx + 0xF8)
        if not (base + SCENE <= ip.value < base + SCENE + len(scene)):
            return 0
        traps.append(ip.value)
        ip.value = base + LAND
        return -1

    def deferred(ctx, headers):
        records = C.create_string_buffer(b''.join(struct.pack('<6I', flags, 0, 16, 0, 0x10000, 0) for flags in headers))
        # Win64 wrapper saves nonvolatiles, constructs the stock frame with
        # disjoint DCB/record/count, and calls the real normalized-count gate.
        code = bytes.fromhex('535541574881ec08070000488dac24000700004889e3')
        code += bytes.fromhex('48b8') + struct.pack('<Q', ctx + 0x12610) + bytes.fromhex('4889437849bf')
        code += struct.pack('<Q', C.addressof(records)) + bytes.fromhex('41bb') + struct.pack('<I', len(headers))
        code += b'\xe8' + struct.pack('<i', SHIFT + 0x22DE7 - (CODE + len(code) + 5))
        code += bytes.fromhex('4881c408070000415f5d5bc3')
        put(CODE, code)
        return C.CFUNCTYPE(C.c_uint32)(base + CODE)()

    veh_handle = k.AddVectoredExceptionHandler(1, veh)
    assert veh_handle
    ctx = 0x123450
    try:
        name = C.create_string_buffer(64)
        assert dll.fixture_setup(name, 64) == 0
        assert b'RTX 5080' in name.value, name.value
        dll.fixture_deferred_install.argtypes = [C.c_size_t, C.c_size_t]
        dll.fixture_deferred_install.restype = C.c_int64
        assert dll.fixture_deferred_install(base, 0x234560) >= 0
        assert deferred(ctx, []) == 1 and not traps
        assert deferred(ctx + 8, [0x20000003]) == 0x800  # stock RIP load after both reject ownership
        assert deferred(ctx, [0x20]) == 2  # no recording
        dll.fixture_deferred_begin.argtypes = [C.c_size_t]
        assert dll.fixture_deferred_begin(base) == 0
        assert deferred(ctx + 16, [0x20]) == 2  # foreign but not known-stock
        dll.fixture_deferred_state(1)
        assert deferred(ctx, [0x60]) == 2  # invalid TLS
        dll.fixture_deferred_state(2)
        assert deferred(ctx, [0x60]) == 2  # rendering scope
        dll.fixture_deferred_state(0)
        for flags in (0x20, 0x40, 0x60):
            assert deferred(ctx, [0, flags | 0x40000000]) == 1
        for op in range(7):
            assert deferred(ctx, [0x20, 0x20000000 | op]) == 2
        assert deferred(ctx, [0x08 | 0x20]) == 2
        assert dll.fixture_deferred_submit() == 0
        assert deferred(ctx, [0x20]) == 2
        assert dll.fixture_deferred_rearm_stale() == 0
        assert deferred(ctx, [0x20]) == 2
        assert dll.fixture_deferred_submit() == 0
        assert len(traps) == 14, len(traps)
        value = C.c_uint32()
        assert dll.fixture_bindblock_run(C.byref(value)) == 0
        assert value.value == 0x7654CAFE, hex(value.value)
        print(f'{name.value.decode()}: descriptor+push readback={value.value:#010x}; x64 stock replay, acquire masks 20/40/60, {len(traps)} focused traps')
    finally:
        k.RemoveVectoredExceptionHandler(veh_handle)
        k.VirtualFree(base, 0, 0x8000)


def attach():
    tools = ROOT / 'tools/title-startup'
    source = (tools / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf8')
    swaps = [
        ('from installers.prim.attach_ps5_reader_deferred import EXPORTS as READER_DEFERRED, install_reader_deferred',
         'from installers.prim.attach_ps5_reader_deferred import EXPORTS as READER_DEFERRED\nfrom attach_ps5_bindblock import EXPORTS as BINDBLOCK, install_bindblock'),
        ('+ READER_DEFERRED +', '+ READER_DEFERRED + BINDBLOCK +'),
        ('    install_reader_deferred(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)',
         '    install_bindblock(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'),
    ]
    for old, new in swaps:
        assert source.count(old) == 1, old
        source = source.replace(old, new)
    script = OUT / 'attach_pr3.py'
    script.write_text(source, encoding='utf8')
    output = OUT / 'pr3-retail.exe'
    try:
        env = os.environ.copy()
        env['PYTHONPATH'] = str(tools) + os.pathsep + env.get('PYTHONPATH', '')
        subprocess.run([sys.executable, str(script), str(BASELINE), str(output)], cwd=tools, env=env, check=True)
        with output.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as pe:
            for va, _ in bind.WINDOWS:
                assert pe_bytes(pe, va + SHIFT, 1) == b'\xe9'
        print('full scratch attach: decoder and depth clear each staged once')
    finally:
        output.unlink(missing_ok=True)


def gpu():
    shader = OUT / 'bindblock.comp'
    shader.write_text('#version 450\nlayout(local_size_x=1) in;\n'
                      'layout(set=0,binding=3,std430) buffer Out { uint val; } out_data;\n'
                      'layout(push_constant) uniform Push { uint value; } pc;\n'
                      'void main() { out_data.val = pc.value; }\n', encoding='ascii')
    spv = OUT / 'bindblock.spv'
    compiler = os.environ.get('GLSLANG_VALIDATOR') or shutil.which('glslangValidator') or 'C:/Program Files/RenderDoc/plugins/spirv/glslangValidator.exe'
    subprocess.run([compiler, '-V', str(shader), '-o', str(spv)], check=True)
    os.environ['SKYLINEVICE_BIND_FIXTURE_SPV'] = str(spv)
    run_thunks(build_dll())


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--gpu', action='store_true')
    p.add_argument('--attach', action='store_true')
    args = p.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    preflight()
    if args.gpu:
        gpu()
    if args.attach:
        attach()
