"""Row 180 next3: cascade/directional-shadow declarations and vertex-layout identity (ELF VAs).

Three call-site detours of ``call 03948FC0`` (``RequireRetailRegisteredShaderEffect``), one
per declaration whose post-call code reads only ``+0xCF8``/``+0xC80`` (and ``+0xC68``/``+0xC78``
for ``im``). A call keeps the exact guest return word; the thunk hands the guest name, flags and
return word to ``skylinevice_row180_next3_declare``. A non-zero result is the CPU effect object
(passtables) and is returned to the caller directly; zero takes the stock call (the original
declaration and its original failure). Each window is a single 5-byte ``call`` that no other
installer touches.

The layout identity (key ``+8`` of ``0252DC90``/``025263C0``) has no patch window of its own: it is
consumed inside the passtables interner (``startup_row180_next3::layout_hash``). This installer
byte-checks the retail code that fixes its semantics so a changed image cannot silently use it.

Install after ``install_row180_passtables`` (any later position is fine: nothing else byte-checks
these windows).
"""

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

EXPORTS = (b"skylinevice_row180_next3_declare",)
ENTRY = sym("RequireRetailRegisteredShaderEffect")

# (ELF call site, effect, bytes of the `lea rdi,[name]` that loads its literal, ELF VA of the lea);
# `xor esi,esi` (flags = 0) is at FLAGS_ZERO[call] (some sites store the previous result in between).
FLAGS_ZERO = {sym("Row180Next3CascadeshadowsProcessing"): sym("Row180Next3FlagsZeroSite5"), sym("LoadRetailCascadedShadowRasterEffect"): sym("Row180Next3FlagsZeroSite6"), sym("Row180Next3FlagsZeroSite4"): sym("Row180Next3FlagsZeroSite7")}
SITES = (
    (sym("Row180Next3CascadeshadowsProcessing"), "cascadeshadows_processing", "488d3d2a31d206", sym("Row180Next3SitesSite26")),
    (sym("LoadRetailCascadedShadowRasterEffect"), "cascadeshadows_rendering", "488d3dd7c2d206", sym("Row180Next3SitesSite28")),
    (sym("Row180Next3FlagsZeroSite4"), "im", "488d3d7217d206", sym("Row180Next3SitesSite30")),
)

# Whole-instruction anchors. HashRenderConfiguration reads the optional identity (key+8) only when
# the pass pair has a fragment stage and uses [rec+0x55] sign / [rec+0x60]; the recipe record is
# written by InternRetailImBufferRecipeWords (vtable 0A295D80 at +0, flags +0x55, hash +0x60).
ANCHORS = {
    sym("test_optional_render_configuration_identity"): "4885f6",           # test rsi,rsi (jnz 0252ED2D): optional identity == key+8
    sym("Row180Next3AnchorsSite9"): "4d8b4908",         # mov r9,[r9+8]               (fragment stage of the pair)
    sym("Row180Next3AnchorsSite10"): "4d85c9",           # test r9,r9 (jz -> identity 0)
    sym("Row180Next3AnchorsSite11"): "807e5500",         # cmp byte [rsi+55h],0        (sign bit: derive from stage inputs)
    sym("Row180Next3AnchorsSite12"): "488b7660",         # mov rsi,[rsi+60h]           (cached layout hash)
    sym("Row180Next3AnchorsSite13"): "488d0578a5d607",   # lea rax,[A295D80]           (record vtable)
    sym("Row180Next3AnchorsSite14"): "488d05d8a2d607",   # lea rax,[A295D80]
    sym("Row180Next3AnchorsSite15"): "8b85b0feffff",     # mov eax,[rbp-150h]          (a4)
    sym("Row180Next3AnchorsSite16"): "c0e00700d8fec0f6", # shl al,7; add al,bl; inc al (flags = a4<<7 + count + 1)
    sym("Row180Next3AnchorsSite17"): "41884555",         # mov [r13+55h],al
    sym("Row180Next3AnchorsSite18"): "c0e007048141",     # shl al,7; add al,81h        (empty record: bit7 = !a4... +0x81)
    sym("Row180Next3AnchorsSite19"): "41884555",
    sym("Row180Next3AnchorsSite20"): "49894d60",         # mov [r13+60h],rcx           (content hash)
    # the four startup layout recipes are built with option a4 = ecx = 0
    sym("Row180Next3AnchorsSite21"): "31d231c9",
    sym("Row180Next3AnchorsSite22"): "31d231c9",
    sym("Row180Next3AnchorsSite23"): "31d231c9",
    sym("Row180Next3AnchorsSite24"): "31d231c9",
}


def _rel32(op, at, target):
    return op + struct.pack("<i", target - at - len(op) - 4)


WINDOWS = {site: _rel32(b"\xe8", site, ENTRY) for site, *_ in SITES}


def install_row180_next3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    checks = [(elf, raw) for elf, raw in WINDOWS.items()]
    checks += [(lea, bytes.fromhex(raw)) for _, _, raw, lea in SITES]
    checks += [(xor, b"\x31\xf6") for xor in FLAGS_ZERO.values()]  # xor esi,esi: flags = 0
    checks += [(elf, bytes.fromhex(raw)) for elf, raw in ANCHORS.items()]
    for elf, raw in checks:
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected row 180 next3 bytes at ELF {elf:#010x}")
    iats = {"declare": export_iat_rva(EXPORTS[0])}
    fragment, patches = bytearray(), []
    for site, _, _, _ in SITES:
        base = scene_code_rva + len(scene_code) + len(fragment)
        raw = WINDOWS[site].hex()
        patches.append((_pe(site), raw, base, b"\xe8"))
        t = _Thunk(base, _pe(site), raw, iats)
        # A CALL at the original call site keeps the exact guest return word.
        t.emit("4c8b9c2400020000498b8bd0000000")  # RCX = guest return word
        t.emit("4889f24889fe")                     # RDX = flags (guest RSI), RSI = name (guest RDI)
        t.image()                                  # RDI = image
        t.call("declare")
        t.emit("4885c0")
        t.rel("0f84", "stock")                     # 0: take the stock call
        t.keep_result()                            # RAX = CPU effect object
        t.restore()
        t.emit("c3")                               # back to the guest caller
        t.at("stock")
        t.restore()
        t.rel("e9", _pe(ENTRY))                    # tail into the stock entry with the guest return word
        fragment.extend(t.finish())
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
