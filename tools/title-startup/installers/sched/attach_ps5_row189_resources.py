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


import struct

PRODUCE = b"skylinevice_prepare_startup_row189_resources"
_RETIRE = b"skylinevice_retire_startup_row189_resources"
EXPORTS = (PRODUCE, _RETIRE)

# Dedicated roots and view calls in the outer and nested constructors.
_CALLS = (
    (0x025D48D0, "e8fb0f0000", "root"),
    (0x025D48F4, "e84792d8fe", "view"),
    (0x025D4928, "e8a30f0000", "root"),
    (0x025D494C, "e8ef91d8fe", "view"),
    (0x025D3426, "e8a5240000", "root"),
    (0x025D3458, "e873240000", "root"),
    (0x025D3483, "e848240000", "root"),
    (0x025D34FA, "488b3b4885ff", "inline"),
    (0x025D4ACB, "e8000e0000", "root"),
    (0x025D4B02, "e83990d8fe", "view"),
    (0x025D4B47, "e8840d0000", "root"),
    (0x025D4B6D, "e8ce8fd8fe", "view"),
    (0x025D64D9, "e8f2f3ffff", "root"),
    (0x025D6510, "e82b76d8fe", "view"),
    (0x025D654D, "e87ef3ffff", "root"),
    (0x025D6573, "e8c875d8fe", "view"),
    (0x025D65AC, "e81ff3ffff", "root"),
    (0x025D65D2, "e86975d8fe", "view"),
    (0x025D660F, "e8bcf2ffff", "root"),
    (0x025D6635, "e80675d8fe", "view"),
    (0x025D666A, "e861f2ffff", "root"),
    (0x025D6697, "e8a474d8fe", "view"),
    (0x025D6726, "e8a5f1ffff", "root"),
    (0x025D675B, "e8e073d8fe", "view"),
    (0x025D6793, "e838f1ffff", "root"),
    (0x025D67B7, "e88473d8fe", "view"),
    (0x025D67F3, "e8d8f0ffff", "root"),
    (0x025D6817, "e82473d8fe", "view"),
    (0x025D687F, "e84cf0ffff", "root"),
    (0x025D68AA, "e89172d8fe", "view"),
    (0x025D68DE, "e8edefffff", "root"),
    (0x025D6902, "e83972d8fe", "view"),
    (0x025D6936, "e895efffff", "root"),
    (0x025D6961, "e8da71d8fe", "view"),
    (0x025D69BC, "e80fefffff", "root"),
    (0x025D69E7, "e85471d8fe", "view"),
    (0x025D6A22, "e8a9eeffff", "root"),
    (0x025D6A4D, "e8ee70d8fe", "view"),
    (0x025D6A7D, "e84eeeffff", "root"),
    (0x025D6AA5, "e89670d8fe", "view"),
    (0x025D4BBE, "e8cd4deffe", "root"),
    (0x025D4BF9, "e8924deffe", "root"),
    (0x025D4C2E, "e85d4deffe", "root"),
    (0x025D4C63, "e8284deffe", "root"),
)

_RETIREMENT = (
    (0x081E45D3, "488b1d36055906"),
    (0x081E4664, "488b1db5045906"),
    (0x081E4777, "488b3d82845906"),
    (0x081E4883, "488b3d7e835906"),
    (0x081E4909, "488b1da0825906"),
    (0x081E4919, "488b1d48025906"),
    (0x081E4945, "488b1d44725906"),
    (0x081E4971, "488b3d48845906"),
    (0x081E497D, "488b3d44845906"),
    (0x081E4989, "488b3d40845906"),
    (0x081E4995, "488b3d3c845906"),
    (0x081E49A1, "488b1d90015906"),
    (0x081E4A10, "488b1d29015906"),
    (0x081E4A7F, "488b1dca005906"),
    (0x081E4AEE, "488b1d33815906"),
    (0x081E4B5D, "488b1dfcff5806"),
    (0x081E4BCC, "488b1d15815906"),
    (0x081E4C3B, "488b1db6805906"),
    (0x081E4CAA, "488b1d67805906"),
    (0x081E4D19, "488b1d187f5906"),
    (0x081E4D88, "488b1db97e5906"),
    (0x081E4DF7, "488b1d0a7f5906"),
    (0x081E4E66, "488b1d0b6d5906"),
    (0x081E4ED5, "488b1dac6c5906"),
    (0x081E4F44, "488b1d5d7c5906"),
    (0x081E504B, "488b1d8e7d5906"),
)


def emit_row189_rotating_route(t):
    """Route the two row 189 wrappers inside the existing shared factory."""
    for parent in (0x025E4A5D, 0x0395FE90):
        t.rel("488d05", parent)
        t.emit("49394308")  # R11 is the outer wrapper RBP.
        t.rel("0f84", "row189_rotating")
    t.rel("e9", "row189_other_parent")
    t.at("row189_rotating")
    t.emit("488b7508ba")
    t.emit(struct.pack("<I", 0x02F3FC79))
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
        (0x02F3DF69, "e8326869ff"),
        (0x0135E038, "cd41e933fbffff"),
        (0x025D4A06, "e855e9ffff"),
        (0x025D4A58, "e833b53701"),
        (0x0394FFAC, "e8affb5eff"),
        (0x02F3FC7E, "89c1b00184c9"),
        (0x025D4B7C, "e81f01ddfd"),
        (0x025D4B81, "e85a180000"),
        (0x025D66F9, "e862ccffff"),
        (0x025D4B86, "e8c5b23701"),
        (0x0394FE8B, "e800010000"),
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
