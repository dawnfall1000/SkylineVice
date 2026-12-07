"""Scaleform render HAL init without a console context (r78, ui/startup_sf_hal_init.rs).

InitHAL 02F37A00 step six, ``02F37B64 call 02C16B20`` (mesh cache, this =
HAL+0x9BA8, RSI = [HAL+0x9BA0], RDX = HAL+0x11C8), refuses a null console
context at ``02C16B29 test rsi,rsi / je 02C16BCF``. The native build keeps
that slot null. The context is otherwise only stored at mesh+0xB0 and passed
to page map/unmap in modes that never read it (0133C980 / 02547DA0 mode 0).

Two cuts, one export (``skylinevice_sf_hal_init``):

* ``02C16B29`` (16 bytes: test / je / store [rbx+0B0h]). A non-null RSI, or a
  null RSI from any caller other than InitHAL's 02F37B64 edge, replays the
  original three instructions (including the je to the original failure).
  For the InitHAL edge with RSI == 0 the bridge (op 0) checks the HAL / mesh
  identities and that the native renderer exists. 1 rejoins 02C16B39 with
  mesh+0xB0 left null: the original body allocates CPU staging, the generated
  quad stream (count/stride seed lane, shape GeneratedQuad) and the vertex /
  index pages, and its own result decides InitHAL. 3 takes the original
  failure 02C16BCF. Anything else stops at the thunk UD2 after the bridge log.
* ``08CF8E0C`` (10 bytes: cmp qword [r15+0B0h],0 / jz 08CF8E7E) in the mesh
  re-configuration 08CF8DA0. With a null context the bridge (op 1) selects
  the rebuild branch 08CF8E16 for a natively bound cache (1) or the original
  store-only branch 08CF8E7E (0). Stock with a context is unchanged.

The op 2 frontier logger is used by attach_ps5_ui_context ring frontiers.
"""

from pathlib import Path as _SV_Path
import sys as _SV_sys
_SV_START = next((p / "tools/title-startup"
                  for p in _SV_Path(__file__).resolve().parents
                  if (p / "tools/title-startup/installers").is_dir()), None)
if _SV_START is None:  # standalone scratch copy with PYTHONPATH
    _SV_START = next(_SV_Path(p).resolve() for p in _SV_sys.path
                     if (_SV_Path(p) / "installers").is_dir())
if str(_SV_START) not in _SV_sys.path:
    _SV_sys.path.insert(0, str(_SV_START))

from installers.symbols import sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe
from installers.prim.attach_ps5_txd_views import _move

EXPORT = b"skylinevice_sf_hal_init"
EXPORTS = (EXPORT,)
OP_ADMIT, OP_PARAMS, OP_FRONTIER = 0, 1, 2

MESH_SITE = (sym("SfHalMeshCacheContextTest"), "4885f60f849d0000004889b3b0000000")
MESH_REJOIN = sym("SfHalMeshCacheContextRejoin")
MESH_FAILURE = sym("SfHalMeshCacheInitFailure")
INIT_HAL_RETURN = sym("ResumeRetailScaleformHalInitAfterMeshCache")
PARAMS_SITE = (sym("SfHalMeshCacheParamsContextTest"), "4983bfb0000000007468")
PARAMS_REBUILD = sym("SfHalMeshCacheParamsRebuild")
PARAMS_STORE_ONLY = sym("SfHalMeshCacheParamsStoreOnly")

# Original bytes that make the cut meaningful (ELF VA, bytes).
ANCHORS = (
    # InitHAL: rsi=[rbx+9BA0]; rdi=rbx+9BA8; rdx=r15; call 02C16B20; test al; jz 02F37C77.
    (sym("ResumeRetailScaleformHalInitAfterMeshCache") - 0x16,
     "488bb3a09b0000488dbba89b00004c89fae8b7efcdff84c00f8406010000"),
    # InitHAL failure path: or [rbx+5C],1; mov rdi,rbx; call 08CF6570.
    (sym("RetailScaleformHalInitFailurePath"), "834b5c014889dfe8ede8db05"),
    # 02C16B20 prologue up to the cut (rbx = mesh, [rbp+8] = caller return).
    (sym("InitializeRetailScaleformHalMeshCache"), "554889e553504889fb"),
    # Rejoin: store rdx at +B8, then the clamps of the original body.
    (MESH_REJOIN, "488993b8000000b918000000"),
    # Original failure: teardown 08CF6BF0, return 0.
    (MESH_FAILURE, "4889dfe819000e0631c0"),
    # Generated quad stream: call IndexBuffer_Create (count/stride shape GeneratedQuad).
    (sym("CountStoreGeneratedQuadWrapperReturn") - 5, "e833000000"),
    # 08CF8DA0: r15 = this (mesh) before the cut; both branch targets.
    (sym("SfHalMeshCacheParamsContextTest") - 0x4D, "4989ff"),
    (PARAMS_REBUILD, "4d8db7c0000000"),
    (PARAMS_STORE_ONLY, "c4e37d39c801"),
)


def build_mesh_cut(base, iat):
    va, original = MESH_SITE
    t = _Thunk(base, _pe(va), original, {"hal": iat})
    t.emit("4885f6")                       # live console context: original path
    t.rel("0f85", "stock")
    t.rel("488d05", _pe(INIT_HAL_RETURN))
    t.emit("48394508")                     # [rbp+8]: only InitHAL's 02F37B64 edge
    t.rel("0f85", "stock")
    # (image, op 0, mesh = RBX, interner = RDX)
    t.emit(_move("rcx", "rdx") + _move("rdx", "rbx") + bytes.fromhex("31f6"))
    t.image()
    t.call("hal")
    t.emit("83f801")
    t.rel("0f84", "native")
    t.emit("83f803")
    t.rel("0f84", "failure")
    t.rel("e9", "reject")
    t.at("native")
    t.restore()
    t.resume(MESH_REJOIN)                  # mesh+0xB0 stays null
    t.at("failure")
    t.restore()
    t.resume(MESH_FAILURE)
    t.at("stock")
    t.restore()
    t.emit("4885f6")                       # test rsi,rsi
    t.rel("0f84", _pe(MESH_FAILURE))       # je 02C16BCF (original refusal)
    t.emit("4889b3b0000000")               # mov [rbx+0B0h],rsi
    t.resume(MESH_REJOIN)
    return t


def build_params_cut(base, iat):
    va, original = PARAMS_SITE
    t = _Thunk(base, _pe(va), original, {"hal": iat})
    t.emit("4983bfb000000000")             # live console context: original rebuild
    t.rel("0f85", "stock")
    t.emit(_move("rdx", "r15") + bytes.fromhex("be01000000"))
    t.image()
    t.call("hal")
    t.emit("83f801")
    t.rel("0f84", "rebuild")
    t.emit("85c0")
    t.rel("0f84", "store_only")
    t.rel("e9", "reject")
    t.at("rebuild")
    t.restore()
    t.resume(PARAMS_REBUILD)
    t.at("store_only")
    t.restore()
    t.resume(PARAMS_STORE_ONLY)
    t.at("stock")
    t.restore()
    t.emit("4983bfb000000000")
    t.rel("0f84", _pe(PARAMS_STORE_ONLY))
    t.resume(PARAMS_REBUILD)
    return t


def windows():
    return (MESH_SITE, PARAMS_SITE) + ANCHORS


def install_sf_hal_init(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for va, raw in windows():
        value = bytes.fromhex(raw)
        if read_instructions(_pe(va), len(value)) != value:
            raise ValueError(f"Unexpected Scaleform HAL init bytes at ELF {va:#010x}")
    iat = export_iat_rva(EXPORT)
    patches = []
    for build, (va, raw) in ((build_mesh_cut, MESH_SITE), (build_params_cut, PARAMS_SITE)):
        t = build(scene_code_rva + len(scene_code), iat)
        scene_code.extend(t.finish())
        patches.append((t.site, raw, t.base, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    return len(patches)
