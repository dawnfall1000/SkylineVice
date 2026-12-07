"""Checked row 189 particle resource producers after the 0x60 state banks."""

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

PRODUCE = b"skylinevice_prepare_startup_row189_resources"
_RETIRE = b"skylinevice_retire_startup_row189_resources"
EXPORTS = (PRODUCE, _RETIRE)

# Dedicated roots and view calls in the outer and nested constructors.
_CALLS = (
    (sym("Row189ResourcesRoot4"), "e8fb0f0000", "root"),
    (sym("Row189ResourcesView"), "e84792d8fe", "view"),
    (sym("Row189ResourcesRoot5"), "e8a30f0000", "root"),
    (sym("Row189ResourcesView2"), "e8ef91d8fe", "view"),
    (sym("Row189ResourcesRoot"), "e8a5240000", "root"),
    (sym("Row189ResourcesRoot2"), "e873240000", "root"),
    (sym("Row189ResourcesRoot3"), "e848240000", "root"),
    (sym("Row189ResourcesInline"), "488b3b4885ff", "inline"),
    (sym("Row189ResourcesRoot6"), "e8000e0000", "root"),
    (sym("Row189ResourcesView3"), "e83990d8fe", "view"),
    (sym("Row189ResourcesRoot7"), "e8840d0000", "root"),
    (sym("Row189ResourcesView4"), "e8ce8fd8fe", "view"),
    (sym("Row189ResourcesRoot12"), "e8f2f3ffff", "root"),
    (sym("Row189ResourcesView5"), "e82b76d8fe", "view"),
    (sym("Row189ResourcesRoot13"), "e87ef3ffff", "root"),
    (sym("Row189ResourcesView6"), "e8c875d8fe", "view"),
    (sym("Row189ResourcesRoot14"), "e81ff3ffff", "root"),
    (sym("Row189ResourcesView7"), "e86975d8fe", "view"),
    (sym("Row189ResourcesRoot15"), "e8bcf2ffff", "root"),
    (sym("Row189ResourcesView8"), "e80675d8fe", "view"),
    (sym("Row189ResourcesRoot16"), "e861f2ffff", "root"),
    (sym("Row189ResourcesView9"), "e8a474d8fe", "view"),
    (sym("Row189ResourcesRoot17"), "e8a5f1ffff", "root"),
    (sym("Row189ResourcesView10"), "e8e073d8fe", "view"),
    (sym("Row189ResourcesRoot18"), "e838f1ffff", "root"),
    (sym("Row189ResourcesView11"), "e88473d8fe", "view"),
    (sym("Row189ResourcesRoot19"), "e8d8f0ffff", "root"),
    (sym("Row189ResourcesView12"), "e82473d8fe", "view"),
    (sym("Row189ResourcesRoot20"), "e84cf0ffff", "root"),
    (sym("Row189ResourcesView13"), "e89172d8fe", "view"),
    (sym("Row189ResourcesRoot21"), "e8edefffff", "root"),
    (sym("Row189ResourcesView14"), "e83972d8fe", "view"),
    (sym("Row189ResourcesRoot22"), "e895efffff", "root"),
    (sym("Row189ResourcesView15"), "e8da71d8fe", "view"),
    (sym("Row189ResourcesRoot23"), "e80fefffff", "root"),
    (sym("Row189ResourcesView16"), "e85471d8fe", "view"),
    (sym("Row189ResourcesRoot24"), "e8a9eeffff", "root"),
    (sym("Row189ResourcesView17"), "e8ee70d8fe", "view"),
    (sym("Row189ResourcesRoot25"), "e84eeeffff", "root"),
    (sym("Row189ResourcesView18"), "e89670d8fe", "view"),
    (sym("Row189ResourcesRoot8"), "e8cd4deffe", "root"),
    (sym("Row189ResourcesRoot9"), "e8924deffe", "root"),
    (sym("Row189ResourcesRoot10"), "e85d4deffe", "root"),
    (sym("Row189ResourcesRoot11"), "e8284deffe", "root"),
)

_RETIREMENT = (
    (sym("Row189ResourcesRetirementAnchor45"), "488b1d36055906"),
    (sym("Row189ResourcesRetirementAnchor46"), "488b1db5045906"),
    (sym("Row189ResourcesRetirementAnchor47"), "488b3d82845906"),
    (sym("Row189ResourcesRetirementAnchor48"), "488b3d7e835906"),
    (sym("Row189ResourcesRetirementAnchor49"), "488b1da0825906"),
    (sym("Row189ResourcesRetirementAnchor50"), "488b1d48025906"),
    (sym("Row189ResourcesRetirementAnchor51"), "488b1d44725906"),
    (sym("Row189ResourcesRetirementAnchor52"), "488b3d48845906"),
    (sym("Row189ResourcesRetirementAnchor53"), "488b3d44845906"),
    (sym("Row189ResourcesRetirementAnchor54"), "488b3d40845906"),
    (sym("Row189ResourcesRetirementAnchor55"), "488b3d3c845906"),
    (sym("Row189ResourcesRetirementAnchor56"), "488b1d90015906"),
    (sym("Row189ResourcesRetirementAnchor57"), "488b1d29015906"),
    (sym("Row189ResourcesRetirementAnchor58"), "488b1dca005906"),
    (sym("Row189ResourcesRetirementAnchor59"), "488b1d33815906"),
    (sym("Row189ResourcesRetirementAnchor60"), "488b1dfcff5806"),
    (sym("Row189ResourcesRetirementAnchor61"), "488b1d15815906"),
    (sym("Row189ResourcesRetirementAnchor62"), "488b1db6805906"),
    (sym("Row189ResourcesRetirementAnchor63"), "488b1d67805906"),
    (sym("Row189ResourcesRetirementAnchor64"), "488b1d187f5906"),
    (sym("Row189ResourcesRetirementAnchor65"), "488b1db97e5906"),
    (sym("Row189ResourcesRetirementAnchor66"), "488b1d0a7f5906"),
    (sym("Row189ResourcesRetirementAnchor67"), "488b1d0b6d5906"),
    (sym("Row189ResourcesRetirementAnchor68"), "488b1dac6c5906"),
    (sym("Row189ResourcesRetirementAnchor69"), "488b1d5d7c5906"),
    (sym("Row189ResourcesRetirementAnchor70"), "488b1d8e7d5906"),
)


def emit_row189_rotating_route(t):
    """Route the two row 189 wrappers inside the existing shared factory."""
    for parent in (sym("Row189ResourcesEmitRow189RotatingRouteSite71"), sym("Row189ResourcesEmitRow189RotatingRouteSite72")):
        t.rel("488d05", parent)
        t.emit("49394308")  # R11 is the outer wrapper RBP.
        t.rel("0f84", "row189_rotating")
    t.rel("e9", "row189_other_parent")
    t.at("row189_rotating")
    t.emit("488b7508ba")
    t.emit(struct.pack("<I", sym("ConstructRetailRootChildPairThroughFactory")))
    t.emit("488b8c24000200004989e84989d9")
    t.image()
    t.call("row189_resources")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f803")
    t.rel("0f85", "result")
    t.emit("31c0")  # Preserve both original wrapper failure arms.
    t.rel("e9", "result")
    t.at("row189_other_parent")


def install_row189_resources(scene_code, scene_code_rva, export_iat_rva,
                             app_retarget, read_bytes):
    """Install the dedicated cuts. The shared factory is wired in row188_189."""
    from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

    iats = {"produce": export_iat_rva(PRODUCE), "retire": export_iat_rva(_RETIRE)}
    base = scene_code_rva + len(scene_code)
    fragment = bytearray()
    patches = []

    def check(elf, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(elf), len(expected)) != expected:
            raise ValueError(f"Unexpected row 189 resource instructions at ELF {elf:#x}")

    def begin(elf, original):
        check(elf, original)
        target = base + len(fragment)
        patches.append((_pe(elf), original, target, b"\xe9"))
        return _Thunk(target, _pe(elf), original, iats)

    # Scope the nested shared operations and preserve original failure edges.
    for elf, code in (
        (sym("Row188189Row188189Anchor42"), "e8326869ff"),
        (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff"),
        (sym("Row189ResourcesRow189ResourcesAnchor76"), "e855e9ffff"),
        (sym("Row189ResourcesRow189ResourcesAnchor77"), "e833b53701"),
        (sym("DispatchRetailRootFactoryWithOptionAndSelector"), "e8affb5eff"),
        (sym("Row189ResourcesRow189ResourcesAnchor79"), "89c1b00184c9"),
        (sym("Row189ResourcesRow189ResourcesAnchor80"), "e81f01ddfd"),
        (sym("Row189ResourcesRow189ResourcesAnchor81"), "e85a180000"),
        (sym("Row189ResourcesRow189ResourcesAnchor82"), "e862ccffff"),
        (sym("Row189ResourcesRow189ResourcesAnchor83"), "e8c5b23701"),
        (sym("Row189ResourcesRow189ResourcesAnchor84"), "e800010000"),
    ):
        check(elf, code)

    for elf, original, kind in _CALLS:
        t = begin(elf, original)
        t.emit("488b7508ba")                  # RSI = original caller, EDX = ELF cut
        t.emit(struct.pack("<I", elf))
        t.emit("488b8c2400020000")             # RCX = _SAVE argument spill
        t.emit("4989e84989d9")                 # R8 = original RBP, R9 = original RBX
        t.image()
        t.call("produce")
        t.emit("85c0")
        t.rel("0f84", "stock")
        if kind != "inline":
            if kind == "view":
                t.emit("83f804")
                t.rel("0f84", "stock")         # RDI already null, title diagnoses it
            t.emit("83f801")
            t.rel("0f84", "native")
            t.emit("83f803")
            t.rel("0f85", "reject")
            t.emit("31c0")
            t.rel("e9", "publish")
            t.at("native")
            t.emit("31c0")                   # Native identity stays in Rust.
            t.at("publish")
            t.keep_result()
            t.restore()
            t.resume()
        else:
            t.rel("e9", "reject")
        t.at("stock")
        t.restore()
        if kind == "inline":
            t.replay()
        else:
            t.replay(1, 5)
        fragment.extend(t.finish())

    for elf, original in _RETIREMENT:
        t = begin(elf, original)
        t.emit("be")
        t.emit(struct.pack("<I", elf))
        t.image()
        t.call("retire")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(3, 7)
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
