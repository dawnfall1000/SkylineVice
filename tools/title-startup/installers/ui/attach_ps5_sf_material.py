"""Scaleform material selection paired with the native child begin (ELF VAs).

startup_sf_child_material.rs. 01A2043B -> 01A238B0 is CPU-only up to
01A23A5A; 01A23A60 is the first read of the legacy context [HAL+9BA0]. The
cut replaces the 14-byte window 01A23A60..01A23A6E (context load + linked
pass load). A live context replays it and resumes at 01A23A6E. With a null
context the bridge records the pass, its 24-byte record and the overridden
begin state in the Begun receipt and the thunk rejoins the CPU tail 01A23A99.
Anything else is the focused UD2 (stock would fault at 01A23A67).

Install after install_ui_context and verify_ui_batch_windows; reader
pipelines byte-checks 01A23A3B..01A23A85 and must not run after this patch.
01A2043B, 00513FC3 and 00512F1B are retargeted by other installers with their
exact return PCs, so the bridge checks those returns at run time instead.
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
from installers.sched.attach_ps5_row188_189 import _Thunk
from installers.prim.attach_ps5_txd_views import _move

SHIFT = 0x10000
SF_CHILD_MATERIAL = b"skylinevice_ordered_sf_child_material"
EXPORTS = (SF_CHILD_MATERIAL,)
# (ELF VA, original, stock resume, native rejoin)
SITE = (sym("SfMaterialSiteAnchor1"), "488b89a09b0000488bb9d8210100", sym("SfMaterialAnchorsAnchor5"), sym("SfMaterialAnchorsAnchor6"))
ANCHORS = (
    # RDX = entry.b8, RDI = [effect+C68], RCX = [interface+1318] (HAL),
    # R8 = [effect+C78], EDX = bextr(word, 15, 9): the live bridge inputs.
    (sym("SelectRetailUiMaterialLinkedPass"), "410fb65708488bb8680c0000498b8d18130000be0f0900004c8b80780c0000c4e248f71497"),
    # The skipped publication: linked-pass compare, ctx+125D8 store, flag byte.
    (sym("SfMaterialAnchorsAnchor5"), "498b34d04839f7756b488b80700c0000488d1452488d14d0488991d82501000fb6420aa80f0f852a080000"),
    (sym("SfMaterialAnchorsAnchor6"), "41c7851889000000000000"),  # rejoin: interface+8918 = 0, CPU tail
    (sym("SfMaterialAnchorsAnchor7"), "4d8dbc1548130000"),          # entry = interface + 0x1348 + 32*key
    (sym("SfMaterialAnchorsAnchor8"), "41807f08ff"),                # entry.b8 == 0xFF leaves before the cut
    (sym("SfMaterialAnchorsAnchor9"), "4d89bd38130000"),            # interface+1338 = entry
    (sym("ReaderPipelinesAnchorsAnchor3"), "498b8730120000"),            # effect = [HAL+1230][row]
    (sym("SfMaterialAnchorsAnchor11"), "488bbd38ffffff4c89d2"),      # RDI = [rbp-C8] interface for 01A2043B
    (sym("SfMaterialAnchorsAnchor12"), "4c89a550ffffff"),            # [rbp-B0] = HAL in 01A1FFA0
    (sym("SfMaterialAnchorsAnchor13"), "48898538ffffff"),            # [rbp-C8] = HAL+1248 in 01A1FFA0
    (sym("SfMaterialAnchorsAnchor14"), "4c8db348120000"),            # HAL ctor: interface = HAL+1248
    (sym("SfMaterialAnchorsAnchor15"), "4889b718130000"),            # interface ctor: [+1318] = owner HAL
)


def build_sf_material(base, iat):
    va, original, resume, rejoin = SITE
    t = _Thunk(base, va + SHIFT, original, {"material": iat})
    t.emit("4883b9a09b000000")                  # cmp qword [rcx+9BA0],0: live context
    t.rel("0f85", "stock")
    # (image, HAL=RCX, interface=R13, frame RBP, effect=RAX, pass=RDX)
    t.emit(_move("r8", "rax") + _move("r9", "rdx") + _move("rsi", "rcx")
           + _move("rcx", "rbp") + _move("rdx", "r13"))
    t.image()
    t.call("material")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(rejoin)
    t.at("stock")
    t.restore()
    t.emit(original)
    t.resume(resume)
    return t


def install_sf_material(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in ANCHORS + (SITE[:2],):
        value = bytes.fromhex(raw)
        if read_instructions(va + SHIFT, len(value)) != value:
            raise ValueError(f"unexpected Scaleform material bytes at ELF {va:08X}")
    t = build_sf_material(scene_code_rva + len(scene_code), export_iat_rva(SF_CHILD_MATERIAL))
    scene_code.extend(t.finish())
    app_retarget(t.site, SITE[1], t.base, b"\xe9")
    return t
