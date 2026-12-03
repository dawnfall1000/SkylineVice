"""Private ELF/PE byte check, executed x64 entry thunk and full scratch attach."""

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

from installers.sched.attach_ps5_row188_189 import _pe
from installers.sched.attach_ps5_row180_postdrain import ANCHORS, CUTS, ENTRY, EXPORTS, READERS, install_row180_postdrain
from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

OUT = ROOT / 'target/wk-postdrain'
ELF = ROOT / '_decomp/ps5-retail/eboot.elf'
BASELINE = ROOT / 'target/ps5-boot-current/retail.exe'
WANT = {va: bytes.fromhex(raw) for va, raw in (*CUTS, *ANCHORS)}

# Pinned IDA xrefs, decoded again as rel32 calls in the original ELF. A
# stock inner call does not imply the containing route bypasses its owner.
EDGES = {
    0x03948FC0: (0x03949B0E,0x03949B23,0x03949B38,0x03949B4D,0x03949B62,0x03949B77,0x03949B9E,0x03949BB3),
    0x0386A690: (0x0386AE1C,0x0386AEAD,0x0386AF11,0x0386AF75,0x0386AFD5,0x0386B05D,0x0386B108,0x0386B16C),
    0x01BC9700: (0x0386AEC8,0x0386AF2C,0x0386AF90,0x0386AFF0,0x0386B123,0x0386B187),
    0x01BC9780: (0x01BC975D,0x0386AE66,0x0386B0A6),
    0x02C1F370: (0x02C20C13,0x02C1D19B,0x0420003A),
    0x040D4180: (0x01BC668C,0x032A469F,0x0386890D,0x0386894B,0x0386A8FE,0x0386A974,0x03DEB46A,0x03DEB4C4,
                 0x040D3FD1,0x040D40AC,0x0854333D,0x08543380,0x08D4E530,0x08D4E5A7,0x08D4E61B),
}


def audit_edges():
    locations = [(site, callee) for callee, sites in EDGES.items() for site in sites]
    windows = [(site, 5) for site, _ in locations]
    original = observations(ELF, True, windows)
    stock = observations(BASELINE, False, windows)
    integrated = observations(OUT / 'integrated-base.exe', False, windows)
    assert original == stock
    for (site, callee), data, pe in zip(locations, original, integrated, strict=True):
        assert data[0] == 0xe8 and site + 5 + struct.unpack_from('<i', data, 1)[0] == callee, (site,callee)
        print(f'{site:08X} → {callee:08X}: ' + ('stock bytes' if pe == data else f'staged {pe.hex()}'))


def install(stock, scene, patch, ascene=0x10000000, iat=0x10010000):
    install_row180_postdrain(scene, ascene, lambda name: iat + 8 * EXPORTS.index(name),
                            lambda *args: patch.append(args),
                            lambda va, n: stock[va - 0x10000][:n], enable=True)


def preflight():
    for path in (ELF, BASELINE, OUT / 'integrated-base.exe'):
        got = observations(path, path == ELF, [(va, len(raw)) for va, raw in WANT.items()])
        mismatches = [f'{va:08x}: {actual.hex()}' for (va, raw), actual in zip(WANT.items(), got, strict=True) if actual != raw]
        assert not mismatches, (path, mismatches)
    for va, raw in WANT.items():
        damaged = dict(WANT, **{})
        damaged[va] = bytes([raw[0] ^ 1]) + raw[1:]
        code, changed = bytearray(), []
        try:
            install(damaged, code, changed)
        except ValueError:
            assert not code and not changed
        else:
            raise AssertionError(f'accepted damaged {va:x}')
    print(f'{len(WANT)} pinned windows match ELF / baseline / prior scratch PE; all mutations rejected atomically')


def x64():
    k32 = c.WinDLL('kernel32', use_last_error=True)
    k32.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k32.VirtualAlloc.restype = c.c_void_p
    k32.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k32.VirtualAlloc(None, 0x10040000, 0x2000, 0x01)
    assert image
    scene_rva, iat, mock, slot, runner = (0x10000000,0x10010000,0x10020000,0x10021000,0x10030000)
    def put(rva, data, prot=0x40):
        assert k32.VirtualAlloc(image+rva, len(data), 0x1000, prot)
        c.memmove(image+rva, bytes(data), len(data))
    def jump(call, frm, dst):
        return call + struct.pack('<i', dst-frm-5)
    def ptr(imm):
        return struct.pack('<Q', imm)
    def install_at(patch):
        va, original, dest, op = patch
        put(va, jump(op, va, dest) + b'\x90' * (len(bytes.fromhex(original))-5))
    scene, patches = bytearray(), []
    install(WANT, scene, patches, scene_rva, iat)
    put(scene_rva, scene)
    assert len(patches) == len(CUTS)
    put(iat, ptr(image+mock) + ptr(image+mock+128), 0x04)
    put(slot, bytes(128), 0x04)
    # Record image, saved RDI, RSI, RDX, RCX, R9, guest return, stack arg, RBP.
    fields = [0x20,0x28,0x30,0x38,0x10,0xd0,0xd8]
    code = bytes.fromhex('49ba') + ptr(image+slot) + bytes.fromhex('49893a49895240')
    for i, off in enumerate(fields, 1):
        code += bytes.fromhex('488b86') + struct.pack('<i',off) + bytes([0x49,0x89,0x42,8*i])
    put(mock, code + bytes.fromhex('418b4248c3'))
    put(mock+128, bytes.fromhex('48b8') + ptr(image+slot) + bytes.fromhex('4889785048897058488950608b4068c3'))
    install_at(patches[0]); install_at(patches[1]); install_at(patches[2])
    site = _pe(ENTRY[0]); ret = site + len(bytes.fromhex(ENTRY[1]))
    put(ret, bytes.fromhex('488b45104801f84801f04801d04801c8415e415f5dc3'))
    # Win64 adapter preserves RBP/RDI/RSI and reserves one stock stack arg.
    prefix = bytes.fromhex('5557564889e5bf11000000be22000000ba33000000b94400000041b9550000006a66')
    put(runner, prefix + jump(b'\xe8',runner+len(prefix),site) + bytes.fromhex('4883c4085e5f5dc3'))
    invoke = c.WINFUNCTYPE(c.c_uint64)(image+runner)
    arr = (c.c_uint64*16).from_address(image+slot)
    try:
        for status,result in ((0,0x110),(1,1),(3,0)):
            arr[9] = status
            assert invoke() == result, (status,list(arr))
            assert list(arr)[:8] == [image,0x11,0x22,0x33,0x44,0x55,image+runner+len(prefix)+5,0x66]
            assert arr[8] != 0
        # Execute a relocated reader then check original RIP-relative LEA.
        va, raw = READERS[0]; rva = _pe(va)
        expected = image + rva + 7 + int.from_bytes(bytes.fromhex(raw)[-4:],'little',signed=True)
        put(rva+7, bytes.fromhex('4889c8c3'))
        assert c.WINFUNCTYPE(c.c_uint64)(image+rva)() == expected
        assert list(arr)[10:13] == [image,expected,0]
        # The thunk restores RSP before each focused UD2. Resume here only for
        # those exact synthetic addresses, through a RET stub with a sentinel.
        stub = image + runner + 128
        put(runner+128, bytes.fromhex('b8dec00000c3'))
        expected_traps = [image+patches[1][2]-2, image+patches[3][2]-2]
        seen = []
        callback = c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
        @callback
        def handler(p):
            record, context = p[0],p[1]
            address = c.c_uint64.from_address(record+16).value
            if c.c_uint32.from_address(record).value != 0xc000001d or address not in expected_traps:
                return 0
            seen.append(address)
            c.c_uint64.from_address(context+248).value = stub
            return -1
        k32.AddVectoredExceptionHandler.argtypes = [c.c_ulong, callback]
        k32.AddVectoredExceptionHandler.restype = c.c_void_p
        k32.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
        cookie = k32.AddVectoredExceptionHandler(1, handler)
        assert cookie
        try:
            arr[9] = 2
            assert invoke() == 0xc0de
            arr[13] = 2
            assert c.WINFUNCTYPE(c.c_uint64)(image+rva)() == 0xc0de
            assert seen == expected_traps
        finally:
            assert k32.RemoveVectoredExceptionHandler(cookie)
    finally:
        assert k32.VirtualFree(image,0,0x8000)
    print('x64: exact SysV spill, original return/stack argument, native success, false, relocated stock reader')


def scratch_attach():
    src = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    decl = 'from installers.prim.attach_ps5_prim_misc import EXPORTS as PRIM_MISC, install_prim_misc'
    tail = '    install_prim_keyedtarget(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)'
    assert src.count(decl) == src.count(tail) == 1 and src.count('+ PRIM_MISC') == 1
    src = src.replace(decl, decl + '\nfrom attach_ps5_row180_postdrain import EXPORTS as ROW180_POSTDRAIN, install_row180_postdrain')
    src = src.replace('+ PRIM_MISC','+ PRIM_MISC + ROW180_POSTDRAIN')
    src = src.replace(tail, tail + '\n    install_row180_postdrain(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions, enable=True)')
    script = OUT / 'attach_ps5_arena_postdrain.py'
    script.write_text(src, encoding='utf-8')
    staged = OUT / 'postdrain.exe'
    staged.unlink(missing_ok=True)
    subprocess.run(['py','-3.12',str(script),str(BASELINE),str(staged)], cwd=ROOT, check=True,
                   env={**os.environ,'PYTHONPATH':str(ROOT / 'tools/title-startup')})
    got = observations(staged, False, [(va,1) for va,_ in CUTS])
    assert got == [b'\xe9'] * len(CUTS), got
    print(f'full scratch attach: {len(CUTS)} non-overlapping jumps read back')


if __name__ == '__main__':
    p = argparse.ArgumentParser()
    p.add_argument('--attach', action='store_true')
    args = p.parse_args()
    preflight()
    audit_edges()
    x64()
    if args.attach:
        scratch_attach()
