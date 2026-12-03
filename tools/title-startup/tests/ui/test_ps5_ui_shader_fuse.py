"""Verify ELF/PE windows; execute both x64 detours; optionally stage full PE."""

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
import struct
import subprocess
import sys
from pathlib import Path

import installers.ui.attach_ps5_ui_shader_fuse as mod

ROOT = _SV_ROOT
ELF = ROOT / "_decomp/ps5-retail/eboot.elf"
BASELINE = ROOT / "target/ps5-boot-current/retail.exe"
PRIOR = ROOT / "target/ps5-boot-native-menu-regular-ui-smh-pe/retail.exe"
WORK = ROOT / "target/wk-uishaderfuse"
SHIFT = 0x10000


def reader(handle, bias=0):
    def read(va, count):
        handle.seek(va + bias)
        return handle.read(count)
    return read


def verify():
    windows = (*mod.CUTS, *mod.ANCHORS, *mod.SHADER_ANCHORS)
    for path, bias in ((ELF, 0x4000), (BASELINE, SHIFT), (PRIOR, SHIFT)):
        with path.open("rb") as handle:
            read = reader(handle, bias)
            for elf, window in windows:
                expected = bytes.fromhex(window)
                assert read(elf, len(expected)) == expected, (path, hex(elf))
        print(f"{path.parent.name}: {len(windows)} checked opcode windows")
    with BASELINE.open("rb") as handle:
        read = reader(handle)
        for site, _ in (*mod.CUTS, *mod.ANCHORS):
            code, patches = bytearray(b"keep"), []
            def corrupt(rva, count):
                return b"\xCC" * count if rva == site + SHIFT else read(rva, count)
            try:
                mod.install_ui_shader_fuse(code, 0x10000000, lambda _: 0x1000, lambda *p: patches.append(p), corrupt)
            except ValueError:
                assert code == b"keep" and not patches
            else:
                raise AssertionError(f"corrupted ELF {site:#x} passed")
    print(f"{len(mod.CUTS) + len(mod.ANCHORS)} preflight corruptions refused before patching")


def execute_thunks():
    k32 = C.WinDLL("kernel32", use_last_error=True)
    k32.VirtualAlloc.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong, C.c_ulong]
    k32.VirtualAlloc.restype = C.c_void_p
    k32.VirtualFree.argtypes = [C.c_void_p, C.c_size_t, C.c_ulong]
    veh_t = C.WINFUNCTYPE(C.c_long, C.POINTER(C.c_void_p))
    k32.AddVectoredExceptionHandler.argtypes = [C.c_ulong, veh_t]
    k32.AddVectoredExceptionHandler.restype = C.c_void_p
    k32.RemoveVectoredExceptionHandler.argtypes = [C.c_void_p]
    k32.RemoveVectoredExceptionHandler.restype = C.c_ulong
    for cut in mod.CUTS:
        elf, window = cut
        f18 = cut == mod.F18
        th, site, iat, adapter, caller, entry, escape = 0x100, 0x800, 0x600, 0x680, 0xA00, 0x900, 0xB00
        code = mod.build_unlink(th, iat, cut, site=site)
        assert code[-2:] == b"\x0f\x0b"
        rip_cell = site + 7 + struct.unpack_from("<i", bytes.fromhex(window), 3)[0] if f18 else 0
        image = k32.VirtualAlloc(None, (rip_cell & ~0xFFF) + 0x1000, 0x2000, 0x01)
        assert image and k32.VirtualAlloc(image, 0x1000, 0x1000, 0x40)
        if f18:
            assert k32.VirtualAlloc(image + (rip_cell & ~0xFFF), 0x1000, 0x1000, 0x04)
        status = 0
        seen, traps = [], []

        @C.WINFUNCTYPE(C.c_uint32, C.c_size_t, C.c_size_t, C.c_uint32, C.c_uint32, C.c_size_t)
        def gate(got_image, wrapper, slot, va, ret):
            seen.append((got_image, wrapper, slot, va, ret))
            return status

        @veh_t
        def catch(exception_pointers):
            record, context = exception_pointers[0], exception_pointers[1]
            if C.c_uint32.from_address(record).value != 0xC000001D:
                return 0
            rip = C.c_uint64.from_address(context + 0xF8)
            if rip.value != image + th + len(code) - 2:
                return 0
            traps.append(rip.value)
            rip.value = image + escape
            return -1

        def put(off, payload):
            data = bytes.fromhex(payload) if isinstance(payload, str) else bytes(payload)
            C.memmove(image + off, data, len(data))

        cookie = k32.AddVectoredExceptionHandler(1, catch)
        assert cookie
        try:
            put(th, code)
            put(iat, struct.pack("<Q", image + adapter))
            target = C.cast(gate, C.c_void_p).value
            put(adapter, bytes.fromhex("4883ec384c894424204189c94189d04889f24889f948b8")
                + struct.pack("<Q", target) + bytes.fromhex("ffd04883c438c3"))
            origin = bytes.fromhex(window)
            put(site, b"\xe9" + struct.pack("<i", th - site - 5) + b"\x90" * (len(origin) - 5))
            if f18:
                # At the inline cut, the original frame and saved registers exist.
                prefix = bytes.fromhex(mod.F18_PROLOGUE + "4889fb89f0")
                put(entry, prefix + b"\xe9" + struct.pack("<i", site - entry - len(prefix) - 5))
                put(rip_cell, struct.pack("<Q", 0xB103F18A01234567))
                put(site + 7, "4c89f0" + mod.F18_EPILOGUE + "c3")
                put(escape, "b8f1f1f1f1" + mod.F18_EPILOGUE + "c3")
            else:
                # Return the original input on replay, after undoing the checked prologue.
                put(site + 6, "4889f8415f5dc3")
                put(escape, "b8f1f1f1f1c3")
            # Win64 -> SysV. Preserve Win nonvolatiles RDI/RSI and align the call.
            prefix = bytes.fromhex("57564883ec084889cf89d6b8ebadfeba")
            dest = entry if f18 else site
            resume = caller + len(prefix) + 5
            put(caller, prefix + b"\xe8" + struct.pack("<i", dest - resume) + bytes.fromhex("4883c4085e5fc3"))
            fn = C.WINFUNCTYPE(C.c_uint64, C.c_size_t, C.c_uint32)(image + caller)
            view, slot = 0x23456789ABC, 0x45
            expected = (image, view, slot, elf, image + resume)
            assert fn(view, slot) == (0xB103F18A01234567 if f18 else view)
            status = 1
            assert fn(view, slot) == (slot if f18 else 0xBAFEADEB)
            status = 2
            assert fn(view, slot) == 0xF1F1F1F1
            assert seen == [expected] * 3 and len(traps) == 1, (cut, seen, traps)
        finally:
            assert k32.RemoveVectoredExceptionHandler(cookie)
            assert k32.VirtualFree(image, 0, 0x8000)
    print("x64: both detours replay stock, return on native unlink, and trap on reject; exact five arguments verified")


def replace_once(source, old, new):
    assert source.count(old) == 1, old
    return source.replace(old, new, 1)


def scratch_attach(dll):
    tool_dir = ROOT / "tools/title-startup"
    source = (tool_dir / "installers/abi/attach_ps5_arena.py").read_text(encoding="utf-8")
    anchor = "from installers.prim.attach_ps5_prim_viewlists import EXPORTS as PRIM_VIEWLISTS, install_prim_viewlists\n"
    source = replace_once(source, anchor, anchor + "from installers.ui.attach_ps5_ui_shader_fuse import EXPORTS as UI_SHADER_FUSE, install_ui_shader_fuse\n")
    source = replace_once(source, "+ PRIM_VIEWLISTS + PRIM_TEXTUREVIEW", "+ PRIM_VIEWLISTS + UI_SHADER_FUSE + PRIM_TEXTUREVIEW")
    anchor = "    install_prim_viewlists(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n"
    source = replace_once(source, anchor, anchor + "    install_ui_shader_fuse(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions)\n")
    WORK.mkdir(exist_ok=True)
    scratch, pe = WORK / "attach_ui_fuse_scratch.py", WORK / "retail-ui-fuse.exe"
    scratch.write_text(source, encoding="utf-8")
    pe.unlink(missing_ok=True)
    subprocess.run([sys.executable, "-B", str(scratch), str(BASELINE), str(pe)], cwd=ROOT, env={**os.environ, "PYTHONPATH": str(tool_dir)}, check=True)
    with pe.open("rb") as handle:
        read = reader(handle, SHIFT)
        for elf, window in mod.CUTS:
            patched = read(elf, len(bytes.fromhex(window)))
            assert patched[:1] == b"\xe9" and patched[5:] == b"\x90" * (len(patched) - 5), hex(elf)
        for elf, window in mod.SHADER_ANCHORS:
            assert read(elf, len(bytes.fromhex(window))).hex() == window, hex(elf)
    symbol = mod.EXPORTS[0].decode()
    imports = subprocess.check_output(["llvm-readobj", "--coff-imports", str(pe)], text=True)
    assert symbol in imports
    if dll:
        exports = subprocess.check_output(["llvm-readobj", "--coff-exports", str(dll)], text=True)
        assert symbol in exports
    print("scratch PE: both unlink jumps verified; generic shader loader stock; matching new import" + (" and DLL export" if dll else ""))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--attach", action="store_true")
    parser.add_argument("--dll", type=Path)
    args = parser.parse_args()
    verify()
    execute_thunks()
    if args.attach:
        scratch_attach(args.dll)


if __name__ == "__main__":
    main()
