"""Offline x64 route fixture, original ELF/PE preflight, and scratch attach."""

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
import re
import struct
import subprocess
import sys
from pathlib import Path

from installers.rt.attach_ps5_scene_retire import CUTS, EXPORTS, install_scene_retire

ROOT = _SV_ROOT
WORK = ROOT / 'target/wk-survey-stops37'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASE = ROOT / 'target/ps5-boot-current/retail.exe'
STAGED = ROOT / 'target/ps5-boot-native-menu-r2-survey1/retail.exe'
SURVEY = tuple(site + 0x10000 for site, _, _, _, _ in CUTS[:5])


def pe_bytes(path, windows):
    with path.open('rb') as f:
        f.seek(0x3c)
        pe, = struct.unpack('<I', f.read(4))
        f.seek(pe + 6)
        count, = struct.unpack('<H', f.read(2))
        f.seek(pe + 20)
        optional, = struct.unpack('<H', f.read(2))
        f.seek(pe + 24 + optional)
        sections = [struct.unpack_from('<III', f.read(40), 12) for _ in range(count)]
        for rva, size in windows:
            for va, raw_size, raw in sections:
                if va <= rva and rva + size <= va + raw_size:
                    f.seek(raw + rva - va)
                    yield f.read(size)
                    break
            else:
                raise AssertionError((path, hex(rva)))


def preflight():
    windows = [(site + 0x10000, join - site) for site, _, join, *_ in CUTS]
    with ELF.open('rb') as f:
        f.seek(0x40)
        ph = struct.unpack('<IIQQQQQQ', f.read(56))
        assert ph[:4] == (1, 1, 0x4000, 0), ph
        for cut, baseline, staged in zip(CUTS, pe_bytes(BASE, windows), pe_bytes(STAGED, windows), strict=True):
            site, original, join, *_ = cut
            expect = bytes.fromhex(original)
            f.seek(site + 0x4000)
            assert f.read(join - site) == baseline and baseline.startswith(expect)
            tail = baseline[len(expect):]
            assert staged == (b'\x0f\x0b' + b'\x90' * 5 + tail if site + 0x10000 in SURVEY else baseline), (cut, staged[:7].hex())
    print('ELF, baseline PE and survey PE match all 6 checked windows and continuation spans')


def attach():
    src = (_SV_START / "installers/abi/attach_ps5_arena.py").read_text(encoding='utf-8')
    wrapper = '''
def _stops37_wrap(fn):
    def run(*args, **kwargs):
        code, rva = args[:2]
        start = rva + len(code)
        result = fn(*args, **kwargs)
        print(f"RANGE {fn.__name__} {start:#x} {rva + len(code):#x}")
        return result
    return run
for _key in tuple(globals()):
    if _key.startswith('install_'):
        globals()[_key] = _stops37_wrap(globals()[_key])

'''
    mutation = '        data[at:at + len(expected)] = b"\\x0f\\x0b".ljust(len(expected), b"\\x90")'
    assert src.count(mutation) == 1
    src = src.replace(mutation, '        print(f"RANGE attach.inline_legacy_renderer_guards {rva:#x} {rva + len(expected):#x}")\n' + mutation)
    integrated = 'from installers.rt.attach_ps5_scene_retire import' in src
    for enable in ((True,) if integrated else (False, True)):
        text = src
        suff = 'integrated' if integrated else ('new' if enable else 'old')
        if enable and not integrated:
            text = 'from installers.rt.attach_ps5_scene_retire import EXPORTS as SCENE_RETIRE, install_scene_retire\n' + text
            assert text.count('+ TRANSIENT_TRANSITION +') == 1
            text = text.replace('+ TRANSIENT_TRANSITION +', '+ SCENE_RETIRE + TRANSIENT_TRANSITION +')
            guard = '    camera_guards = []'
            assert text.count(guard) == 1
            text = text.replace(guard, '    install_scene_retire(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n\n' + guard)
            for rva in SURVEY:
                text, count = re.subn(rf'^        \(0x{rva:08X}, bytes\.fromhex.*\n', '', text, flags=re.M)
                assert count == 1
        text = text.replace('\ndef attach(data,', '\n' + wrapper + '\ndef attach(data,')
        scratch = WORK / f'attach_{suff}.py'
        output = WORK / f'attach_{suff}.exe'
        scratch.write_text(text, encoding='utf-8')
        output.unlink(missing_ok=True)
        import os
        env = os.environ | {'PYTHONPATH': str(_SV_START)}
        proc = subprocess.run([sys.executable, str(scratch), str(BASE), str(output)], env=env, text=True, capture_output=True)
        (WORK / f'attach_{suff}.log').write_text(proc.stdout + proc.stderr, encoding='utf-8')
        assert proc.returncode == 0, proc.stderr
        ranges = [line.split()[1:] for line in proc.stdout.splitlines() if line.startswith('RANGE ')]
        for rva in SURVEY:
            owner = [n for n, a, b in ranges if int(a, 16) <= rva < int(b, 16)]
            assert owner == ([] if enable else ['attach.inline_legacy_renderer_guards']), (hex(rva), owner)
        if enable:
            windows = [(site + 0x10000, 7) for site, *_ in CUTS]
            for (rva, _), code in zip(windows, pe_bytes(output, windows), strict=True):
                target = rva + 5 + struct.unpack_from('<i', code, 1)[0]
                owner = [n for n, a, b in ranges if int(a, 16) <= target < int(b, 16)]
                assert code[:1] == b'\xe9' and owner == ['install_scene_retire']
        print(f'full {suff} scratch attach: {len(ranges)} traced ranges')
        if not enable:
            output.unlink()


def route(idx, status):
    K = C.WinDLL('kernel32', use_last_error=True)
    K.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    K.VirtualAlloc.restype = C.c_void_p
    K.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    K.SetErrorMode(3)
    base = K.VirtualAlloc(None, 0x10000000, 0x2000, 1)
    assert base
    pages = set()

    def write(rva, data):
        for page in range(rva & ~4095, (rva + len(data) + 4095) & ~4095, 4096):
            if page not in pages:
                assert K.VirtualAlloc(base + page, 4096, 0x1000, 0x40) == base + page
                pages.add(page)
        C.memmove(base + rva, data, len(data))

    scene_rva, iat, shim = 0x1000, 0x4000, 0x4100
    code = bytearray()
    patch = {}
    def patcher(site, old, target, opcode):
        patch[site] = opcode + struct.pack('<i', target - site - 5) + b'\x90' * 2
    spans = [(site + 0x10000, join - site) for site, _, join, *_ in CUTS]
    original = dict(zip((site for site, _ in spans), pe_bytes(BASE, spans), strict=True))
    install_scene_retire(code, scene_rva, lambda name: iat if name in EXPORTS else -1,
                         patcher, lambda site, n: original[site][:n])
    called = []
    @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_uint32)
    def callback(image, elf):
        called.append((image, elf))
        return status
    def u64(n):
        return struct.pack('<Q', n)
    write(scene_rva, bytes(code))
    write(iat, u64(base + shim))
    # Translate SysV (RDI/ESI) to Win64 (RCX/EDX) for the fixture callback.
    write(shim, bytes.fromhex('4889f989f24883ec2848b8') + u64(C.cast(callback, C.c_void_p).value)
          + bytes.fromhex('ffd04883c428c3'))
    site, old, join, stores, _ = CUTS[idx]
    rva = site + 0x10000
    cell = rva + 7 + struct.unpack_from('<i', bytes.fromhex(old), 3)[0]
    value = 0x348ab930dd
    write(cell, u64(value))
    for neighbor, _ in stores:
        write(neighbor + 0x10000, u64(value))
    write(rva, patch[rva])
    assert idx in range(len(CUTS))
    # Expose reloaded RBX/RDI on cold path, and the native rejoin sentinel.
    # Win64 nonvolatiles RBX/RDI/RSI are saved by the entry and restored by exits.
    write(rva + 7, (bytes.fromhex('4889f8') if idx == 3 else bytes.fromhex('4889d8')) + bytes.fromhex('5e5f5bc3'))
    write(join + 0x10000, b'\xb8' + struct.pack('<I', 0x55aa) + bytes.fromhex('5e5f5bc3'))
    write(0x6000, bytes.fromhex('535756e9') + struct.pack('<i', rva - 0x6008))
    try:
        got = C.WINFUNCTYPE(C.c_uint64)(base + 0x6000)()
    except OSError as error:
        assert status == 2 and error.winerror & 0xFFFFFFFF == 0xC000001D
        assert called == [(base, site)], called
        assert K.VirtualFree(base, 0, 0x8000)
        return
    assert status != 2, 'reject did not trap'
    assert called == [(base, site)], called
    assert got == (value if status == 0 else 0x55aa), hex(got)
    for neighbor, _ in stores:
        assert C.c_uint64.from_address(base + neighbor + 0x10000).value == (value if status == 0 else 0)
    assert K.VirtualFree(base, 0, 0x8000)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach', action='store_true')
    parser.add_argument('--reject', type=int)
    args = parser.parse_args()
    if args.reject is not None:
        route(args.reject, 2)
        return
    WORK.mkdir(parents=True, exist_ok=True)
    preflight()
    for idx in range(len(CUTS)):
        route(idx, 0)
        route(idx, 1)
        rejection = subprocess.run([sys.executable, __file__, '--reject', str(idx)], capture_output=True)
        assert rejection.returncode == 0, (rejection.returncode, rejection.stderr)
    print('x64: 6 replay, 6 native rejoin, 6 intentional UD2 routes')
    if args.attach:
        attach()


if __name__ == '__main__':
    main()
