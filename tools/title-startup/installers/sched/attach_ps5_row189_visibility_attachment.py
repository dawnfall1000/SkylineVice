"""Checked retail row 189 keyed visibility attachment and its stock consumers."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    name: f"skylinevice_{name}_startup_row189_visibility_attachment".encode()
    for name in ("prepare", "guard", "retire")
}
EXPORTS = tuple(_SYMBOLS.values())

_PRODUCER = (0x0386D4B3, "e8d8d1ffff")
_FACTORY = 0x0386A690
_RELEASE = (0x081D87B0, "e89b657ffb")
_RELEASE_TARGET = 0x039CED50
_READERS = (
    (0x011D8BE6, "488d051310e90b"),  # capture of the slot's address
    (0x011DC21F, "488b35dad9e80b"),
    (0x011DC7E3, "488b3516d4e80b"),
    (0x011EC4B9, "4c8b2d40d7e70b"),
    (0x02523727, "488b35d264b40a"),  # first metadata read before recipe allocation
    (0x025310F1, "488b35088bb30a"),
    (0x02F921E7, "4c8b3d127a0d0a"),
    (0x02F92362, "4c8b3d97780d0a"),
)
_REGISTRATIONS = (
    (0x02523735, "e8a6fdffff", 0x025234E0),
    (0x025237A5, "e8f6000000", 0x025238A0),
    (0x025237EE, "e8ad000000", 0x025238A0),
    (0x0252387C, "e81f000000", 0x025238A0),  # optional registration branch
    (0x02531119, "e8c223ffff", 0x025234E0),  # later recipe copy
)
_RECIPE_READER = 0x025310F1  # reader whose null result skips the pass registrations
_RECIPE_COPY = 0x02531119    # later recipe copy through 025234E0
_CHECKS = (
    # Do not check the preceding CALL retargeted by the VFX buffer installer.
    (0x025235E8, "4881c710040000e83c9e3401"),
    (0x0386D430, "554889e541574156534883ec28"),
    (0x0386D444, "4889fb498b07488945e0e89dfdffff4889df4189c6e8e2fcffff"),
    (0x0386D45E, "488b359bc77f09488d55c2488d4dd0c5f857c0664489326689420266c742040100"
                 "c6420a01c742060103ff0066c7420b0000c6420d13c5f811014883ec08bf2e002e00"
                 "41b8010000004531c96a006a0068a8000000"),
    (0x0386D4B8, "4883c4204889053dc77f09"),
    (0x0386A6DC, "66833a000f84d002000066837a02000f84c5020000"),
    (0x0386A8FE, "e87d988600"),
    (0x0386A922, "c6460c00e8b5c6ca04"),  # full-range view recipe's metadata byte is zero
    (0x085170EC, "8a430c41884713"),  # recipe +C to guest alias +13
    (0x040D4884, "cd41"),
    (0x0252351D, "418a4f1341880e"),
    (0x02523518, "4d85ff7407"),  # null first view preserves zero in the pack
    (0x025239CB, "e8a06b0000488b43604885c074054c89ffffd0"),
    (0x025239F9, "e8a2d50106"),  # preserve stock variant-cache warmup
    (0x0252A608, "ff5350"),       # callback may populate the live record
    (0x000012D0, "c3"),           # initializer, not an assertion about writeback
    (0x040D4467, "4c8b3d92da2f0a"),  # row-252 physical slot zero
    (0x081D87A9, "488b3d5014e904"),  # original VFX retire rejoin (not its hook)
    (0x081D87B5, "48891d4414e904"),
    (0x039CED5A, "66f00fc15f10"),
    (0x09E8DF08, "4b000000ac0f0000"),  # engine format 03, identity RGBA
    (0x09EC53F8, "0e00000004000000"),  # AGC format 4B, layout 14 / UINT
    (0x09EC57EC, "04010101040420202020"),  # layout 14, four 32-bit components
    _PRODUCER, _RELEASE, *_READERS,
    *((site, stock) for site, stock, _ in _REGISTRATIONS),
)


def install_row189_visibility_attachment(scene_code, scene_code_rva, export_iat_rva,
                                         app_retarget, read_instructions):
    """Append thunks after checking every patch and ABI anchor before writing."""
    for site, stock in _CHECKS:
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 189 visibility attachment bytes at ELF {site:#010x}")

    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []

    def begin(site, stock, opcode=b"\xe8"):
        entry = base + len(fragment)
        struct.pack("<i", entry - _pe(site) - 5)
        patches.append((_pe(site), stock, entry, opcode))
        return _Thunk(entry, _pe(site), stock, iats)

    def guarded(t, site, emulate=False):
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.image()
        t.call("guard")
        if emulate:
            # r24-g5: status 1 = the native owner is active; the caller emulates the
            # stock null-view behavior (see _EMULATED) instead of trapping.
            t.emit("83f801")
            t.rel("0f84", "emulate")
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()

    def return_null(t):
        t.restore()
        t.emit("b800000000c3")  # Keep title flags and the real guest return word.

    t = begin(*_PRODUCER)
    t.emit("4c8b9c2400020000")  # saved spill; +D0 is the return pushed by the detoured CALL
    for compare in (
        "81ff2e002e00",            # EDI = packed pass key
        "4183f801",                # R8D = 1
        "4585c9",                  # R9D = 0
        "4c8d55c24c39d2",          # RDX = RBP-3E (spec)
        "4c8d55d04c39d1",          # RCX = RBP-30 (clear)
        "4981bbd8000000a8000000",  # [guest RSP+8] = 0xA8
        "4983bbe000000000",        # [guest RSP+0x10] = 0
        "4983bbe800000000",        # [guest RSP+0x18] = 0
    ):
        t.emit(compare)
        t.rel("0f85", "bad_recipe")
    t.emit("41b901000000")
    t.rel("e9", "prepare")
    t.at("bad_recipe")
    t.emit("4531c9")
    t.at("prepare")
    # SysV: image, wrapper's original caller return, prior, spec, clear, recipe_ok.
    t.emit("4989c84889d14889f2488b7508")
    t.image()
    t.call("prepare")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f803")
    t.rel("0f84", "native")  # zero extent: same RAX as stock zero-result arm
    t.emit("83f804")
    t.rel("0f85", "reject")
    t.restore()
    t.emit("cd410f0b")  # cold allocation diagnostic; never invent a usable result
    t.at("native")
    return_null(t)     # original 0386D4B8/BC adjusts stack and publishes null
    t.at("stock")
    t.restore()
    t.resume(_FACTORY)  # tail-jump retains the original return and stack args
    fragment.extend(t.finish())

    for site, stock in _READERS:
        t = begin(site, stock, b"\xe9")
        emulate = site == _RECIPE_READER
        guarded(t, site, emulate)
        t.replay(3, 7)
        if emulate:
            # 025310F1 `mov rsi,[D069C00]; test rsi,rsi; jz 025311EF`: with the native
            # owner the guest cell stays null, so skipping would silently drop the
            # visibility pass registrations at 0253118F/025311DE. RSI=1 only selects the
            # registration arm; _RECIPE_COPY below never dereferences it.
            t.at("emulate")
            t.restore()
            t.emit("be01000000")  # mov esi, 1
            t.resume()
        fragment.extend(t.finish())

    for site, stock, target in _REGISTRATIONS:
        t = begin(site, stock)
        emulate = site == _RECIPE_COPY
        guarded(t, site, emulate)
        t.resume(target)
        if emulate:
            # 025234E0(out=RDI, view=RSI, ref=RDX) with a null-equivalent first view: out.q=0
            # (view +0x13 is zero, 085170EC), out.w=ref[+0x13] when ref is nonnull. Its
            # transient 8-byte allocate/free pair has no other effect.
            t.at("emulate")
            t.restore()
            t.emit("48c7070000000066c747080000" "4885d27406" "8a4a13" "884f08" "c3")
        fragment.extend(t.finish())

    t = begin(*_RELEASE)
    t.emit("4889fe")  # retire(image, stock RDI)
    t.image()
    t.call("retire")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    return_null(t)  # skip unsafe stock release; B5 still executes original slot clear
    t.at("stock")
    t.restore()
    t.resume(_RELEASE_TARGET)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
