"""Attach native image ownership after the stock dimension metadata stores."""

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

from installers.vkcore.attach_ps5_row181_mirror import _Thunk
from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


_PE = 0x10000
_CHECK = b"skylinevice_check_nested_dimensions_create"
_ROOT = b"skylinevice_publish_nested_dimensions_root"
_ALIAS = b"skylinevice_publish_nested_dimensions_alias"
_RETIRE = b"skylinevice_retire_nested_dimensions"
EXPORTS = (_CHECK, _ROOT, _ALIAS, _RETIRE)


def install_nested_display_dimensions(scene_code, scene_code_rva, export_iat_rva, app_retarget):
    def install(elf, stock, emit):
        thunk = _Thunk(scene_code_rva + len(scene_code))
        emit(thunk, bytes.fromhex(stock))
        app_retarget(elf + _PE, stock, thunk.base, b"\xe9")
        scene_code.extend(thunk.code)

    def invoke(thunk, symbol, factory, arguments):
        thunk.code.extend(_SAVE)
        thunk.raw(arguments)
        thunk.raw("be")
        thunk.code.extend(struct.pack("<I", factory))
        thunk.rel("488d3d", 0)
        thunk.raw("c5f877")
        thunk.rel("ff15", export_iat_rva(symbol))
        thunk.raw("84c075020f0b")
        thunk.code.extend(_RESTORE)

    def checked_call(elf, stock, symbol, factory, arguments):
        def emit(thunk, original):
            invoke(thunk, symbol, factory, arguments)
            thunk.stock_call(elf, original)

        install(elf, stock, emit)

    def publish(elf, stock, symbol, factory, arguments):
        def emit(thunk, original):
            end = elf + _PE + len(original)
            # The last instruction is the original RIP-relative wrapper store.
            displacement = struct.unpack_from("<i", original, len(original) - 4)[0]
            thunk.code.extend(original[:-7])
            thunk.rel("488905", end + displacement)
            invoke(thunk, symbol, factory, arguments)
            thunk.rel("e9", end)

        install(elf, stock, emit)

    for factory, call, store, frame_inputs in (
        (sym("CreateRetailRow179PackedDisplayTarget"), "e8cef8ffff", "4889050f586a08", "488d4dd04c8d45e0"),
        (sym("CreateRetailPackedLensDisplayTarget"), "e810edffff", "4883c420488905dd2d6a08", "488d4da24c8d45b0"),
        (sym("CreateRetailUintDisplayDimensionTarget"), "e8aaecffff", "4883c4204889055f2d6a08", "488d4d944c8d45b0"),
    ):
        checked_call(factory, call, _CHECK, factory, "4889f2")
        publish(factory + 5, store, _ROOT, factory, "4889c2" + frame_inputs)

    publish(sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor1"), "488905492d6a08", _ALIAS, sym("CreateRetailUintDisplaySampledAlias"), "4889c2")
    publish(sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor3"), "488905062d6a08", _ALIAS, sym("CreateRetailUintDisplayWritableAlias"), "4889c2")

    for factory, releases in (
        (sym("CreateRetailRow179PackedDisplayTarget"), ((sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor13"), "e8a8abcd04"), (sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor14"), "e8c872cd04"))),
        (sym("CreateRetailPackedLensDisplayTarget"), ((sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor15"), "e8c6961600"), (sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor16"), "e8cf321600"))),
        (sym("CreateRetailUintDisplayDimensionTarget"), ((sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor17"), "e898961600"), (sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor18"), "e883321600"))),
        (sym("CreateRetailUintDisplaySampledAlias"), ((sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor19"), "e8524836fe"), (sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor20"), "e840e435fe"))),
        (sym("CreateRetailUintDisplayWritableAlias"), ((sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor21"), "e8c48836fe"), (sym("NestedDisplayDimensionsNestedDisplayDimensionsAnchor22"), "e8c32436fe"))),
    ):
        for elf, stock in releases:
            checked_call(elf, stock, _RETIRE, factory, "4889fa")
