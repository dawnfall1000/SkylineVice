"""Command-recorder preflight, actual AMD64 guard execution and RTX 5080 fixture.

Default: ELF/PE byte checks and x64. --gpu: isolated Rust/Vulkan fixture.
--attach: exercise the scratch combined installer. No title launches.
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
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

from installers.frame.attach_ps5_cmd_recorders import SPAN_ENTRIES, WINDOWS, emit_guard, emit_span
from installers.sched.attach_ps5_row188_189 import _pe
from tests.frame.test_ps5_frame_completion import K32
from tests.prim.test_ps5_prim_agcdirect import observations

HERE = _SV_START
ROOT = HERE.parents[1]
SCRATCH = Path('C:/Users/n1ght/AppData/Local/hermes/cache/scratch')
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
STAGED = ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'

def replace_once(text, old, new):
    assert text.count(old) == 1, old
    return text.replace(old, new, 1)


def preflight():
    cuts = SPAN_ENTRIES + tuple((va, code) for va, code, _, _ in WINDOWS)
    ranges = [(va, len(bytes.fromhex(code))) for va, code in cuts]
    expected = [bytes.fromhex(code) for _, code in cuts]
    for path, is_elf in ((ROOT / '_decomp/ps5-retail/eboot.elf', True), (BASELINE, False), (STAGED, False)):
        actual = observations(path, is_elf, ranges)
        assert actual == expected, (path, [x.hex() for x in actual])
        print(f'preflight: {path.name} ({path.parent.name}), {len(ranges)} windows')
    constants = observations(ROOT / '_decomp/ps5-retail/eboot.elf', True,
                             [(0x09C8FE60, 32), (0x09C8E000, 32), (0x09C8B3A0, 32), (0x0851A0C3, 10)])
    assert constants[-1][:2] == b'\x48\xb8'  # movabs rax, imm64
    assert struct.unpack('<13Q', b''.join(constants[:3]) + constants[-1][2:]) == tuple(lane << 56 for lane in range(13))
    print('preflight: all 13 stock initial stamps match ELF constants')


def x64():
    size = 0x02000000
    image = K32.VirtualAlloc(None, size, 0x3000, 0x40)
    if not image:
        raise c.WinError(c.get_last_error())
    seen = []
    traps = set()
    hits = []
    cursor = 0x4000
    trap_return = 0x1000

    def write(rva, data):
        c.memmove(image + rva, bytes(data), len(data))

    mock = 0x2000
    scratch = 0x3000
    iat = 0x3800
    word = lambda i: c.c_uint64.from_address(image + scratch + i * 8)
    write(trap_return, bytes.fromhex('b8adde0000c3'))
    # SysV mock captures (image, kind, value) and returns EAX = word(3).
    write(mock, bytes.fromhex('48b8') + struct.pack('<Q', image + scratch) + bytes.fromhex('48893848897008488950108b4018c3'))
    write(iat, struct.pack('<Q', image + mock))

    @c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
    def veh(info):
        rip = c.c_uint64.from_address(info[1] + 0xF8)
        if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value not in traps:
            return 0
        hits.append(rip.value)
        rip.value = image + trap_return
        return -1

    cookie = K32.AddVectoredExceptionHandler(1, veh)
    assert cookie
    try:
        for window in WINDOWS:
            va, code, kind, _ = window
            thunk = emit_guard(cursor, window, iat)
            assert thunk[-2:] == b'\x0f\x0b'
            write(cursor, thunk)
            traps.add(image + cursor + len(thunk) - 2)
            resume = _pe(va) + len(bytes.fromhex(code))
            if kind == 0:
                # Observe the actual rbp spill of R8 at the DCB mid-body cut.
                write(resume, bytes.fromhex('488b8578ffffffc3'))
                # Win64 wrapper: r10d=ecx, r8=rdx, synthetic RBP frame.
                prefix = bytes.fromhex('554889e54881ec900000004189ca4989d0')
                suffix = bytes.fromhex('4889ec5dc3')
            else:
                # SysV resumes below the actual push rbp/mov rbp,rsp/push r15.
                write(resume, bytes.fromhex('89d0415f5dc3'))
                prefix = bytes.fromhex('4883ec0889ca')  # Win64 rcx -> SysV rdx.
                suffix = bytes.fromhex('4883c408c3')
            shim = (cursor + len(thunk) + 0xf) & ~0xf
            call_end = shim + len(prefix) + 5
            write(shim, prefix + b'\xe8' + struct.pack('<i', cursor - call_end) + suffix)
            function = c.WINFUNCTYPE(c.c_uint64, c.c_uint64, c.c_uint64)(image + shim)
            control, register = 0x1234bb7d, 0x9898deaf1234beef
            for status, expected in ((0, register if kind == 0 else control), (2, 0xdead)):
                word(3).value = status
                before = len(hits)
                assert function(control, register) == expected, hex(va)
                assert tuple(word(i).value for i in range(3)) == (image, kind, control if kind != 2 else control & 0xff)
                assert len(hits) == before + (status != 0), hex(va)
            seen.append(va)
            cursor = (call_end + len(suffix) + 0xff) & ~0xff
        # SysV ABI mock captures all live-ins and supplies a full-width stamp.
        write(mock, bytes.fromhex('48b8') + struct.pack('<Q', image + scratch) +
              bytes.fromhex('4889384889700848895010488948184c894020488b4028c3'))
        for va, code in SPAN_ENTRIES:
            thunk = emit_span(cursor, va, code, iat)
            write(cursor, thunk)
            traps.add(image + cursor + len(thunk) - 2)
            resume = _pe(va) + len(bytes.fromhex(code))
            write(resume, bytes.fromhex('4889f8415f5dc3'))  # restored RDI, stock prologue balanced
            shim = (cursor + len(thunk) + 0xf) & ~0xf
            prefix = bytes.fromhex('57564883ec084889cf89d6')
            suffix = bytes.fromhex('4883c4085e5fc3')
            call_end = shim + len(prefix) + 5
            write(shim, prefix + b'\xe8' + struct.pack('<i', cursor - call_end) + suffix)
            function = c.WINFUNCTYPE(c.c_uint64, c.c_uint64, c.c_uint32)(image + shim)
            receiver, flag, stamp = 0x7777777722221111, 0x12341201, 0x12345678876543
            for value, expected in ((2**64-1, receiver), (stamp, stamp), (2**64-2, 0xdead)):
                word(5).value = value
                before = len(hits)
                assert function(receiver, flag) == expected, hex(va)
                assert tuple(word(i).value for i in range(5)) == (image, receiver, flag, va, image + call_end)
                assert len(hits) == before + (value == 2**64-2), hex(va)
            cursor = (call_end + len(suffix) + 0xff) & ~0xff
    finally:
        K32.RemoveVectoredExceptionHandler(cookie)
        K32.VirtualFree(image, 0, 0x8000)
    assert len(seen) == len(WINDOWS)
    print(f'x64: {len(seen)} windows, ABI argument sentinels, exact stock continuations, focused UD2')


def attach(scratch):
    source = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    imports = 'from installers.prim.attach_ps5_prim_agcdirect import EXPORTS as PRIM_AGCDIRECT, install_prim_agcdirect\n'
    setup = '    install_prim_agcdirect(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    args = '(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    if 'from installers.frame.attach_ps5_frame_completion import' not in source:
        source = replace_once(source, imports, imports + 'from installers.frame.attach_ps5_frame_completion import EXPORTS as FRAME_COMPLETION, install_frame_completion\n')
        source = replace_once(source, '+ ROW180_GPU_SCRATCH + DEFAULT_READERS', '+ ROW180_GPU_SCRATCH + DEFAULT_READERS + FRAME_COMPLETION')
        source = replace_once(source, setup, setup + '    install_frame_completion' + args)
    if 'from installers.frame.attach_ps5_cmd_recorders import' not in source:
        source = replace_once(source, imports, imports + 'from installers.frame.attach_ps5_cmd_recorders import EXPORTS as CMD_RECORDERS, install_cmd_recorders\n')
        source = replace_once(source, '+ FRAME_COMPLETION', '+ FRAME_COMPLETION + CMD_RECORDERS')
        setup = '    install_frame_completion' + args
        source = replace_once(source, setup, setup + '    install_cmd_recorders' + args)
    script = scratch / 'attach_scratch.py'
    script.write_text(source, encoding='utf-8')
    out = scratch / 'retail.exe'
    result = subprocess.run([sys.executable, str(script), str(BASELINE), str(out)], cwd=HERE,
                            capture_output=True, text=True, env={**os.environ, 'PYTHONPATH': str(HERE)})
    print(result.stdout[-1500:], result.stderr[-3500:])
    result.check_returncode()
    sites = [(va, 1) for va, *_ in WINDOWS + SPAN_ENTRIES]
    assert observations(out, False, sites) == [b'\xe9'] * len(sites)
    print('scratch integrated attach:', out)



def gpu(scratch):
    subprocess.run(['cargo', 'test', '--locked', '--release', '-p', 'sv-frame',
                    '--target-dir', str(scratch / 'build'), 'cmd_recorders', '--',
                    '--test-threads=1', '--nocapture'], check=True, cwd=_SV_ROOT)


def build(scratch):
    """Compile the integrated lane-0 wiring with a private build directory."""
    target = scratch / 'build'
    subprocess.run(['cargo', 'build', '--locked', '--release', '-p', 'skylinevice-arena-host',
                    '--target-dir', str(target)], check=True, cwd=ROOT)
    dll = target / 'release/skylinevice_arena.dll'
    exports = subprocess.check_output(['llvm-readobj', '--coff-exports', str(dll)], text=True)
    assert all(f'Name: {name}' in exports for name in ('skylinevice_cmd_recorder_guard', 'skylinevice_command_span'))
    print('integrated build contains skylinevice_cmd_recorder_guard')


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--gpu', action='store_true')
    p.add_argument('--attach', action='store_true')
    p.add_argument('--build', action='store_true')
    args = p.parse_args()
    preflight()
    x64()
    if args.gpu or args.attach or args.build:
        with tempfile.TemporaryDirectory(prefix='cmdrec-', dir=SCRATCH) as path:
            scratch = Path(path)
            if args.gpu:
                gpu(scratch)
            if args.attach:
                attach(scratch)
            if args.build:
                build(scratch)


if __name__ == '__main__':
    main()
