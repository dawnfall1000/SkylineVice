"""Row 180 next-stops: native CPU effect objects at ``RequireRetailRegisteredShaderEffect``.

One checked entry detour (ELF VA; PE RVA = VA + 0x10000):

* ``03948FC0``  ``push rbp; mov rbp,rsp; push r15`` (the first three whole
  instructions, 6 bytes). The thunk passes ``(image, RDI = name, RSI = flags,
  guest return word)`` to ``skylinevice_row180_effect_declare``. A non-zero result
  is the CPU effect object (``[obj+0xC80]`` technique hashes, ``[obj+0xCF8]``
  count) and is returned to the caller directly; zero replays the original
  prologue and continues at ``03948FC6`` (stock declaration, i.e. the original
  failure path for names that are not admitted).

Admission lives in Rust (:mod:`startup_row180_next`): only the call sites in
``SITES`` below, only their exact effect name and only a zero flag byte (SIL).
Existing per-callsite and group arms retain precedence. In particular the
successful deferred group arm skips both publication-only sites below.

Install this *after* every installer that byte-checks the prologue of
``03948FC0``.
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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_effect_declare",)

ENTRY = (sym("RequireRetailRegisteredShaderEffect"), "554889e54157")  # push rbp; mov rbp,rsp; push r15

# (ELF call site, effect name, ELF `lea rdi,[rip+d]` that loads the name, its bytes)
SITES = (
    (sym("Row180NextAnchorsAnchor15"), "im", sym("Row180NextSitesSite3"), "488d3d98032c07"),
    (sym("Row180NextInstanceCulling"), "InstanceCulling", sym("Row180NextSitesSite5"), "488d3d369f2b07"),
    (sym("Row180NextDeferredCube"), "deferred_cube", sym("Row180NextSitesSite7"), "488d3db72f2c07"),
    (sym("Row180NextEntityCoarseVoxelization"), "EntityCoarseVoxelization", sym("Row180NextSitesSite9"), "488d3d5ede7d03"),
    (sym("Row180NextDeferredVolume"), "deferred_volume", sym("Row180NextSitesSite11"), "488d3d80ae3006"),
    (sym("Row180NextHeightBufferOffset"), "height_buffer_offset", sym("Row180NextSitesSite13"), "488d3dbd7d3106"),
)

# Byte-checked context. Whole instructions only; every window is position
# independent between the ELF and the PE (constant +0x10000 shift).
ANCHORS = (
    (sym("Row180NextAnchorsAnchor14"), "41564155415453" "4881ec08010000"),  # rest of the prologue
    (sym("Row180NextAnchorsAnchor15"), "e8ee61fb00" "488905c7915709"),       # call; mov [BF0BFA0], rax
    (sym("Row180NextInstanceCulling"), "e8d920fb00" "4889055a7d5d09"),       # call; mov [..], rax
    (sym("Row180NextDeferredCube"), "e8be0dfb00" "488905173a5609"),       # call; mov [..], rax
    (sym("Row180NextEntityCoarseVoxelization"), "e8928d4cfd" "4889050b2ea805"),       # call; mov [..], rax
    (sym("Row180NextAnchorsAnchor19"), "31f6" "488905c25eaa07" "e8adf4ffff"),  # flag; previous publication; call
    (sym("Row180NextAnchorsAnchor20"), "488d3dd1bd3006" "31f6" "488905b55eaa07"),  # deferred_volume publication
    (sym("Row180NextAnchorsAnchor21"), "31f6" "488905555eaa07" "e808f4ffff" "488905515eaa07"),
    *((lea, bytes_) for _, _, lea, bytes_ in SITES),
)


def install_row180_next(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    """Checked entry hook; stock for every caller the Rust owner does not admit."""
    for elf, stock in (ENTRY, *ANCHORS):
        raw = bytes.fromhex(stock)
        if read_instructions(_pe(elf), len(raw)) != raw:
            raise ValueError(f"Unexpected row 180 next bytes at ELF {elf:#010x}")
    elf, stock = ENTRY
    base = scene_code_rva + len(scene_code)
    t = _Thunk(base, _pe(elf), stock, {"declare": export_iat_rva(EXPORTS[0])})
    # _SAVE: 0x80 red zone + 10 pushed qwords = 0xd0 below the guest return word.
    t.emit("4c8b9c24000200004d8b83d0000000")  # R8 = guest return word
    t.emit("4889f2" "4889fe" "4c89c1")        # RDX=flags(old RSI), RSI=name(old RDI), RCX=return
    t.image()                                 # RDI = image base
    t.call("declare")
    t.emit("4885c0")
    t.rel("0f84", "stock")                    # 0: replay the stock declaration
    t.keep_result()                           # RAX = CPU effect object
    t.restore()
    t.emit("c3")                              # back to the guest caller
    t.at("stock")
    t.restore()
    t.replay()                                # original 6 bytes, then 03948FC6
    code = t.finish()
    app_retarget(_pe(elf), stock, base, b"\xe9")
    scene_code.extend(code)
