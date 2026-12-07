"""Checked upload hooks for the four authored startup geometry builders."""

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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_UPLOAD = b"skylinevice_upload_row180_geometry"
_RETIRE = b"skylinevice_retire_row180_geometry"
_NATIVE = b"skylinevice_startup_row180_geometry_native"
EXPORTS = (_UPLOAD, _RETIRE, _NATIVE)


def install_row180_geometry(scene_code, scene_code_rva, export_iat_rva,
                            app_retarget, read_bytes):
    iats = {key: export_iat_rva(name) for key, name in
            (("upload", _UPLOAD), ("retire", _RETIRE), ("native", _NATIVE))}
    fragment, patches = bytearray(), []
    base = scene_code_rva + len(scene_code)

    def check(elf, stock):
        expected = bytes.fromhex(stock)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 geometry instructions at ELF {elf:#x}")

    def begin(elf, stock):
        check(elf, stock)
        addr = base + len(fragment)
        patches.append((_pe(elf), stock, addr, b"\xe9"))
        return _Thunk(addr, _pe(elf), stock, iats)

    for elf, stock in (
        (sym("Row180GeometryRow180GeometryAnchor2"), "e886f274fc"),
        (sym("Row180GeometryRow180GeometryAnchor3"), "e867060000"), (sym("Row180GeometryRow180GeometryAnchor4"), "e82b000000"),
        (sym("Row180GeometryRow180GeometryAnchor5"), "e88f020000"), (sym("Row180GeometryRow180GeometryAnchor6"), "e8d30c0000"),
        (sym("Row180GeometryRow180GeometryAnchor7"), "e82faeffff"), (sym("Row180GeometryRow180GeometryAnchor8"), "e873b8ffff"),
        (sym("Row180GeometryRow180GeometryAnchor9"), "e8c1b4ffff"), (sym("Row180GeometryRow180GeometryAnchor10"), "e80da5ffff"),
        (sym("Row180GeometryRow180GeometryAnchor11"), "e8a6c990ff"), (sym("Row180GeometryRow180GeometryAnchor12"), "e88ec990ff"),
    ):
        check(elf, stock)

    for stream, elf, stock in (
        (0, sym("Row180GeometryRow180GeometrySite13"), "e851080000"), (1, sym("Row180GeometryRow180GeometrySite14"), "e80e080000"),
    ):
        t = begin(elf, stock)
        # R9 = descriptor, R8 = shell, RCX = stride:count, RSI = frame.
        t.emit("4d89c14d89f089f148c1e2204809d14889ee")
        t.emit(b"\xba" + struct.pack("<I", stream))
        t.image()
        t.call("upload")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f84", "success")
        t.emit("83f803")
        t.rel("0f84", "failed")
        t.emit("83f804")
        t.rel("0f85", "reject")
        # The stock allocator may raise INT41 on exhaustion before returning false.
        t.restore()
        t.emit("cd41b800000000")
        t.resume()
        t.at("failed")
        t.emit("31c0")
        t.rel("e9", "return")
        t.at("success")
        t.emit("b801000000")
        t.at("return")
        t.keep_result()
        t.restore()
        t.resume()
        t.at("stock")
        t.restore()
        # Match the original return address and stack arguments on replay.
        t.emit("50")
        t.rel("488d05", _pe(elf + 5))
        t.emit("48870424")
        t.rel("e9", _pe(sym("InitializeRetailCountStrideBufferBacking")))
        fragment.extend(t.finish())

    # Stock draw arms select the mesh wrapper before reading its subobjects.
    for mesh, elf, stock in (
        (0, sym("Row180GeometryRow180GeometrySite15"), "488b3d2da3570a"), (0, sym("Row180GeometryRow180GeometrySite16"), "488b3dac888408"),
        (1, sym("Row180GeometryRow180GeometrySite17"), "4c8b3d348c8408"), (2, sym("Row180GeometryRow180GeometrySite18"), "488b3de0878408"),
        (3, sym("Row180GeometryRow180GeometrySite19"), "4c8b35d0898408"),
    ):
        t = begin(elf, stock)
        t.test_mask("native", 1 << mesh)
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())

    t = begin(sym("Row180GeometryTAnchor1"), "4c8b35422ba205")
    t.image()
    t.call("retire")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    t.replay(3, 7)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
