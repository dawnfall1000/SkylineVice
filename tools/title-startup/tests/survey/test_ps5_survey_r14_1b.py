"""Offline regression for row-180 trailmapRender parameter-wrapper admission."""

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

from tests.prim.test_ps5_prim_agcdirect import ROOT, observations

SITE = 0x03948ED5
WRAPPER = 0x03948E30
CTOR = 0x03949320
RETURN = 0x0637E44B
PE_SHIFT = 0x10000
OUT = ROOT / 'target/wk-stop-r14-1b'


def pe(va):
    return va + PE_SHIFT


def preflight():
    from installers.survey.attach_ps5_survey_r14_1b import EXPORTS, WINDOWS, install_survey_r14_1b

    assert EXPORTS == (b'skylinevice_row180_passtables_is_effect',)
    expected = {va: bytes.fromhex(raw) for va, raw in WINDOWS}
    for path, is_elf in (('_decomp/ps5-retail/eboot.elf', True),
                         ('target/ps5-boot-current/retail.exe', False)):
        raw = observations(ROOT / path, is_elf, [(va, len(b)) for va, b in expected.items()])
        assert dict(zip(expected, raw, strict=True)) == expected, path
    for va, raw in expected.items():
        for offset in {0, len(raw) - 1}:
            broken = {**expected, va: raw[:offset] + bytes([raw[offset] ^ 1]) + raw[offset+1:]}
            patch, scene = [], bytearray()
            try:
                install_survey_r14_1b(scene, 0x10000000, lambda _: 0x10001000,
                                      lambda *args: patch.append(args), lambda r, _: broken[r-PE_SHIFT])
            except ValueError:
                assert not patch and not scene
            else:
                raise AssertionError(f'accepted corrupted window {va:#x}+{offset}')
    print('ELF/baseline opcode proof and atomic corrupt-window rejection')


def fixture(dll):
    from installers.survey.attach_ps5_survey_r14_1b import WINDOWS, install_survey_r14_1b

    k = c.WinDLL('kernel32', use_last_error=True)
    k.VirtualAlloc.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong, c.c_ulong]
    k.VirtualAlloc.restype = c.c_void_p
    k.VirtualFree.argtypes = [c.c_void_p, c.c_size_t, c.c_ulong]
    image = k.VirtualAlloc(None, 0x10100000, 0x2000, 0x04)
    assert image
    scene_va, iat, mock, drv, frame, box = (0x10000000 + 0x1000*i for i in range(6))

    def emit(rva, data, prot=0x40):
        assert k.VirtualAlloc(image+rva, len(data), 0x1000, prot)
        c.memmove(image+rva, bytes(data), len(data))

    def mov(ops, value):
        return bytes.fromhex(ops) + struct.pack('<Q', value)

    def word(index):
        return c.c_uint64.from_address(image+box+8*index)

    try:
        expected = {pe(va): bytes.fromhex(raw) for va,raw in WINDOWS}
        scene, patches = bytearray(), []
        install_survey_r14_1b(scene, scene_va, lambda _: iat,
                              lambda *args: patches.append(args), lambda r, _: expected[r])
        (site, _, dst, opcode), = patches
        assert site == pe(SITE) and opcode == b'\xe9'
        emit(0x10005000, bytes(80), 0x04)
        emit(frame, bytes(16), 0x04)
        emit(scene_va, scene)
        emit(iat, struct.pack('<Q', image+mock), 0x04)
        # Stub `is_effect(image, effect)` records arguments and returns a controlled u32.
        emit(mock, mov('49bb',image+box+40) + bytes.fromhex('49893b49897308418b4310c3'))
        emit(site, opcode+struct.pack('<i', dst-site-5)+b'\xc3')  # fixture wrapper continuation
        # Stock ctor sees original arguments and exact guest return at [rsp].
        emit(pe(CTOR), mov('49bb',image+box)+bytes.fromhex('49893b4989730849895310488b0c2449894b18b8a5000000c3'))
        # Driver loads guest parameters and a synthetic wrapper frame, then tail-jumps to site.
        # The site's `ret` returns into the driver's cleanup; the stock ctor returns to site+5 first.
        args = (c.c_uint64*4)(0x1111,0x2222,0,image+frame)
        emit(drv, bytes.fromhex('5557564889c8488b38488b7008488b5010488b6818')
             + mov('48b8',image+site) + bytes.fromhex('ffd05e5f5dc3'))
        run = c.WINFUNCTYPE(c.c_uint64,c.c_void_p)(image+drv)
        frame_return = c.c_uint64.from_address(image+frame+8)
        for guest_return, status, queries in ((pe(RETURN),0,True), (pe(RETURN)+1,1,False)):
            frame_return.value = image+guest_return
            for i in range(8): word(i).value = 0
            word(7).value = status
            assert run(c.addressof(args)) == 0xa5
            assert [word(i).value for i in range(4)] == [0x1111,0x2222,0,image+site+5]
            assert [word(i).value for i in (5,6)] == ([image,0x2222] if queries else [0,0])
        # Catch only this emitted UD2; resume at a fixture RET with no stock call.
        expected_rip = image + scene_va + len(scene) - 2
        assert scene[-2:] == b'\x0f\x0b'
        trap_stub = drv + 0x100
        emit(trap_stub, bytes.fromhex('b8d2000000c3'))
        caught = []
        callback = c.WINFUNCTYPE(c.c_long, c.POINTER(c.c_void_p))
        k.AddVectoredExceptionHandler.argtypes = [c.c_ulong, callback]
        k.AddVectoredExceptionHandler.restype = c.c_void_p
        k.RemoveVectoredExceptionHandler.argtypes = [c.c_void_p]
        k.RemoveVectoredExceptionHandler.restype = c.c_ulong

        @callback
        def handler(info):
            rip = c.c_uint64.from_address(info[1] + 248)
            if c.c_uint32.from_address(info[0]).value != 0xc000001d or rip.value != expected_rip:
                return 0
            caught.append(rip.value)
            rip.value = image + trap_stub
            return -1

        handle = k.AddVectoredExceptionHandler(1, handler)
        assert handle
        try:
            frame_return.value = image + pe(RETURN)
            for i in range(8):
                word(i).value = 0
            word(7).value = 1
            assert run(c.addressof(args)) == 0xd2
            assert caught == [expected_rip]
            assert [word(i).value for i in range(4)] == [0]*4
            assert [word(i).value for i in (5,6)] == [image,0x2222]
        finally:
            assert k.RemoveVectoredExceptionHandler(handle)
        if dll:
            exports = c.WinDLL(os.path.abspath(dll))
            owner = exports.skylinevice_row180_passtables_is_effect
            c.c_void_p.from_address(image+iat).value = c.cast(owner,c.c_void_p).value
            # 0x2222 is not a readable object. The real owner only compares identity.
            assert run(c.addressof(args)) == 0xa5
    finally:
        k.VirtualFree(image,0,0x8000)
    print('x64: exact stock return word and arguments; only trailmapRender wrapper queries ownership')


def scratch_attach():
    from installers.survey.attach_ps5_survey_r14_1b import WINDOWS

    OUT.mkdir(exist_ok=True, parents=True)
    source = (ROOT / 'tools/title-startup/installers/abi/attach_ps5_arena.py').read_text(encoding='utf-8')
    install = '    install_effect_registry(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n'
    assert source.count(install) == 1
    source = source.replace(
        install, install + '    install_survey_r14_1b(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n')
    anchor = 'from installers.effects.attach_ps5_effect_registry import '
    assert source.count(anchor) == 1
    source = source.replace(anchor, 'from installers.survey.attach_ps5_survey_r14_1b import install_survey_r14_1b\n'+anchor)
    script = OUT / 'attach_r14_1b.py'
    script.write_text(source, encoding='utf-8')
    output = OUT / 'retail-r14-1b.exe'
    output.unlink(missing_ok=True)
    subprocess.run(['py','-3.12','-B',str(script),str(ROOT/'target/ps5-boot-current/retail.exe'),str(output)],
                   cwd=ROOT,env={**os.environ,'PYTHONPATH':str(ROOT/'tools/title-startup')},check=True)
    (data,) = observations(output,False,[(WINDOWS[0][0],5)])
    assert data[0] == 0xe9
    print('scratch attach: installed JMP read back')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--attach',action='store_true')
    parser.add_argument('--dll')
    args = parser.parse_args()
    preflight()
    fixture(args.dll)
    if args.attach:
        scratch_attach()
