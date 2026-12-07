"""Checked F08/F18 unlink detours; no patch to the generic FXDB loader."""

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

EXPORTS = (b"skylinevice_unlink_ui_deferred_view",)
F08 = (sym("UiShaderFuseF08Anchor1"), "554889e54157")
F18 = (sym("UiShaderFuseF18Anchor2"), "4c8b3500a4580a")
CUTS = F08, F18
F18_PROLOGUE = "554889e54157415641554154534883ec18"
F18_EPILOGUE = "4883c4185b415c415d415e415f5d"
ANCHORS = (
    (sym("MenuWitnessR63ShotWarmUnlinkCall"), "e854010000"),
    (sym("MenuWitnessR63ShotWarmSlotLookup"), "488b1d9ee8530a"),
    (sym("MenuWitnessR63ShotWarmRecordMatch"), "4c8b2d5be8530a"),
    (sym("UiShaderFuseAnchorsSite6"), F18_PROLOGUE),
    (sym("UiShaderFuseAnchorsAnchor7"), "4c8b3db3a3580a"),
    (sym("UiShaderFuseAnchorsSite8"), F18_EPILOGUE),
    (sym("UiShaderFuseAnchorsAnchor9"), "e823a8b1fe498b7f08"),
)
# Evidence anchors, separate from install checks. Other installers own some
# derived readers and are free to guard/bypass them; none patches the loader
# here. Addresses are ELF VAs.
SHADER_ANCHORS = (
    (sym("UiShaderFuseShaderAnchorsAnchor10"), "554889e54157"),
    (sym("UiShaderFuseShaderAnchorsAnchor11"), "e89e030000"),
    (sym("assemble_effect_record_from_stage_references"), "e8bc55fdff"),
    (sym("LinkRetailFxdbGraphicsPass"), "e84b51ffff"),
)


def build_unlink(base, iat, cut, *, site=None):
    elf, window = cut
    thunk = _Thunk(base, _pe(elf) if site is None else site, window, {"unlink": iat})
    if cut == F08:
        thunk.emit("89f24889fe4c8b9c24000200004d8b83d0000000")
        # EDX=ESI (slot), RSI=RDI (view), R8=original [rsp] (return).
    elif cut == F18:
        thunk.emit("4889de89c24c8b4508")
        # RSI=RBX (view), EDX=EAX (resolved tag-2 slot), R8=[rbp+8].
    else:
        raise ValueError(f"unknown deferred view unlink cut: {cut!r}")
    thunk.emit(b"\xb9" + struct.pack("<I", elf))
    thunk.image()
    thunk.call("unlink")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.rel("0f82", "stock")
    thunk.restore()
    if cut == F18:
        thunk.emit(F18_EPILOGUE)  # No list lock acquired on the native arm.
    thunk.emit("c3")
    thunk.at("stock")
    thunk.restore()
    thunk.replay(*( () if cut == F08 else (3, 7)))
    return thunk.finish()


def install_ui_shader_fuse(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for elf, window in (*CUTS, *ANCHORS):
        expected = bytes.fromhex(window)
        if read_instructions(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected UI deferred-view bytes at ELF {elf:#010x}")
    iat = export_iat_rva(EXPORTS[0])
    code = bytearray()
    patches = []
    for elf, window in CUTS:
        thunk = scene_code_rva + len(scene_code) + len(code)
        code.extend(build_unlink(thunk, iat, (elf, window)))
        patches.append((_pe(elf), window, thunk, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
