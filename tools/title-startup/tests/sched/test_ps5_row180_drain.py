"""Offline row-180 drain preflight and stock x64 gate fixture; never runs retail.exe."""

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
import hashlib
import mmap
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from installers.sched.attach_ps5_row180_drain import PE_SHIFT, WINDOWS, preflight_row180_drain

HERE = _SV_START
ROOT = HERE.parents[1]
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
PRIOR_STAGE = ROOT / 'target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe'


def load_elf(path):
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as b:
        table = struct.unpack_from('<Q', b, 0x20)[0]
        stride, count = struct.unpack_from('<HH', b, 0x36)
        loads = [struct.unpack_from('<II6Q', b, table + i * stride) for i in range(count)]
    return [(v, n, o) for t, flags, o, v, _, n, _, _ in loads if t == 1]


def load_pe(path):
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as b:
        nt = struct.unpack_from('<I', b, 60)[0]
        count = struct.unpack_from('<H', b, nt + 6)[0]
        size = struct.unpack_from('<H', b, nt + 20)[0]
        return [struct.unpack_from('<III', b, nt + 24 + size + 40 * i + 12) for i in range(count)]


def at(data, segments, va, n):
    for start, raw, off in segments:
        if start <= va and va + n <= start + raw:
            return data[off + va - start:off + va - start + n]
    raise ValueError(f'not file-backed: {va:08X}')


def preflight(path, elf=False):
    segments = (load_elf if elf else load_pe)(path)
    with path.open('rb') as f, mmap.mmap(f.fileno(), 0, access=mmap.ACCESS_READ) as data:
        delta = PE_SHIFT if elf else 0
        return preflight_row180_drain(lambda rva, n: at(data, segments, rva - delta, n))


def ret(n):
    return b'\xb8' + struct.pack('<I', n) + b'\xc3'


def x64_fixture():
    assert C.sizeof(C.c_void_p) == 8
    k = C.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k.VirtualAlloc.restype = C.c_void_p
    k.VirtualProtect.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.POINTER(C.c_ulong)]
    k.VirtualProtect.restype = C.c_int
    k.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    k.VirtualFree.restype = C.c_int
    k.GetCurrentProcess.restype = C.c_void_p
    k.FlushInstructionCache.argtypes = [C.c_void_p, C.c_void_p, C.c_size_t]
    k.FlushInstructionCache.restype = C.c_int
    caller = C.CFUNCTYPE(C.c_uint32, C.c_void_p)

    def run(prefix, raw, offset, args, restore=b''):
        # Use the exact conditional branch displacement from the ELF. The two
        # stand-ins just mark branch destinations, not GPU work or title returns.
        base = k.VirtualAlloc(None, 0x1000, 0x3000, 0x04)
        if not base:
            raise C.WinError(C.get_last_error())
        try:
            fallthrough = prefix + raw + restore + ret(1)
            taken = restore + ret(2)
            C.memmove(base, fallthrough, len(fallthrough))
            C.memmove(base + len(prefix) + len(raw) + offset, taken, len(taken))
            if not k.VirtualProtect(base, 0x1000, 0x20, C.byref(C.c_ulong())):
                raise C.WinError(C.get_last_error())
            if not k.FlushInstructionCache(k.GetCurrentProcess(), base, 0x1000):
                raise C.WinError(C.get_last_error())
            return [caller(base)(v) for v in args]
        finally:
            k.VirtualFree(base, 0, 0x8000)

    state = C.create_string_buffer(0x730)
    flag = C.c_ubyte.from_buffer(state, 0x714)
    raw = bytes.fromhex(WINDOWS[0x01963F7B])
    disp = struct.unpack_from('<i', raw, len(raw) - 4)[0]
    for value, expected in [(0, 2), (1, 1), (2, 2), (255, 2)]:
        flag.value = value
        assert run(b'\x57\x48\x89\xcf', raw, disp, [C.addressof(state)], restore=b'\x5f') == [expected]
    for site in [0x000B48FA, 0x08524E48]:
        raw = bytes.fromhex(WINDOWS[site])
        assert run(b'\x89\xc8', raw, raw[-1], [0xfff00000, 0xfff00001, 0]) == [2, 1, 2]
    print('x64: 4 camera-gate and 6 submit-size branch cases passed (stock bytes, synthetic endpoints)')


def attach():
    src = (HERE / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    anchor = '    def replace_instructions(start, end, expected_digest, code):\n'
    # Check before other installers can change descendants of the drain.
    integration = ('    from installers.sched.attach_ps5_row180_drain import preflight_row180_drain\n'
                   '    preflight_row180_drain(read_instructions)\n\n')
    assert src.count(anchor) == 1
    env = {**os.environ, 'PYTHONPATH': os.pathsep.join([str(HERE), os.environ.get('PYTHONPATH', '')]),
           'PYTHONDONTWRITEBYTECODE': '1'}
    cache = Path.home() / 'AppData/Local/hermes/cache/scratch'
    with tempfile.TemporaryDirectory(dir=cache, prefix='row180-drain-') as name:
        work = Path(name)
        script = work / "installers/abi/attach_ps5_arena.py"
        script.write_text(src.replace(anchor, integration + anchor), encoding='utf-8')
        for variant in [script, HERE / script.name]:
            output = work / (f'{int(variant == script)}.exe')
            subprocess.run([sys.executable, str(variant), str(BASELINE), str(output)], cwd=ROOT, env=env, check=True)
        hashes = []
        for variant in ['0.exe', '1.exe']:
            with (work / variant).open('rb') as f:
                hashes.append(hashlib.file_digest(f, 'sha256').hexdigest())
        assert hashes[0] == hashes[1], hashes
        print(f'scratch integrated output byte-identical to unmodified attach: {hashes[0]}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--integrate', action='store_true')
    args = parser.parse_args()
    count = preflight(ELF, elf=True)
    assert preflight(BASELINE) == preflight(PRIOR_STAGE) == count
    print(f'{count} stock windows match original ELF and both PEs')
    x64_fixture()
    if args.integrate:
        attach()


if __name__ == '__main__':
    main()
