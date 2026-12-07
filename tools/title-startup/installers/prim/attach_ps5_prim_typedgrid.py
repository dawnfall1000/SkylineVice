"""Checked entry detours for the typed grid root and sampled-view companion.

The first direct pair has a checked lifecycle. Native admission remains
explicitly gated on lowering its stock readers. The raw entry is owned by
the shared raw-view dispatcher.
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

EXPORTS = (b"skylinevice_prim_typedgrid_entry", b"skylinevice_prim_typedgrid_lifecycle")
ROOT = sym("CreateRetailTypedDisplayGridBuffer")
RAW = sym("PrimRawviewRaw")
SAMPLED = sym("CreateRetailBufferSampledViewAlias")
PROLOGUE = "554889e541574156"
ENTRY_WINDOWS = ((ROOT, PROLOGUE), (SAMPLED, PROLOGUE))
RECREATE = sym("PrimTypedgridRecreate")
LIFECYCLE_WINDOWS = (
    (RECREATE, "48833d2d054f0b000f85f5050000"),
    (sym("PrimTypedgridLifecycleWindowsAnchor6"), "488b3d53ff4e0b"),  # recreate: first alias release
    (sym("PrimTypedgridLifecycleWindowsAnchor7"), "488b3d03ff4e0b"),  # recreate: first root release
    (sym("PrimTypedgridLifecycleWindowsAnchor8"), "488b1d2f1bdc06"),  # teardown: first alias handling
    (sym("PrimTypedgridLifecycleWindowsAnchor9"), "488b3d611adc06"),  # teardown: first root release
    (sym("PrimTypedgridLifecycleWindowsAnchor10"), "c5f811052b2d4509"),  # clear publications before init
)
PRERENDER_STORE = sym("ComputeRetailBufferByteExtent")
PRERENDER_WINDOW = "0fafd685d2"  # imul edx,esi; test edx,edx (stock JE follows)
WINDOWS = ENTRY_WINDOWS + LIFECYCLE_WINDOWS + ((PRERENDER_STORE, PRERENDER_WINDOW),)


def prerender_thunk(base, iat):
    t = _Thunk(base, _pe(PRERENDER_STORE), PRERENDER_WINDOW, {"entry": iat})
    t.image()
    t.emit(b"\xbe" + PRERENDER_STORE.to_bytes(4, "little"))
    # Pass a two-word local on aligned outgoing stack space, not in _SAVE's YMM spill.
    t.emit("4883ec1048892c2448895c24084889e2")  # [rsp]=RBP, [rsp+8]=RBX; RDX=rsp
    t.call("entry")
    t.emit("4883c41085c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f84", "ready")
    t.emit("83f803")
    t.rel("0f84", "allocation_failure")
    t.emit("83f804")
    t.rel("0f85", "reject")
    t.restore()
    t.resume(sym("PrimTypedgridPrerenderThunkSite11"))  # stock embedded-view validation assert, not a bypass
    t.at("allocation_failure")
    t.restore()
    t.resume(sym("Row180HairGlobalBuffersAnchorsAnchor77"))  # real backing allocation failure: stock free and null
    t.at("ready")
    t.restore()
    t.resume(sym("PrimTypedgridPrerenderThunkSite13"))  # stock canary and RAX=RBX return
    t.at("stock")
    t.restore()
    t.replay()  # set original flags for the stock zero-size JE
    return t.finish()



def entry_thunk(base, site, resume, iat, original=PROLOGUE):
    """SysV (image, ELF entry, spill*); 0 stock, 1 owned (null result), 3 owned root
    (RAX = the record the host wrote at spill+0x40, r22-p2), else focused stop."""
    t = _Thunk(base, resume - len(bytes.fromhex(original)), original, {"entry": iat})
    t.emit("488b942400020000")  # RDX = _SAVE spill pointer
    t.image()
    t.emit(b"\xbe" + site.to_bytes(4, "little"))
    t.call("entry")
    t.emit("83f803")
    t.rel("0f84", "owned_root")
    t.emit("83f801")
    t.rel("0f87", "reject")
    t.rel("0f82", "stock")
    t.restore()
    t.emit("31c0c3")  # Native identity is in the host registry, no guest object.
    t.at("owned_root")
    t.restore()       # RAX = host-published engine record; the stack is untouched at entry
    t.emit("c3")
    t.at("stock")
    t.restore()
    t.replay()
    return t.finish()


def lifecycle_thunk(base, elf, iat, original):
    t = _Thunk(base, _pe(elf), original, {"lifecycle": iat})
    t.image()
    t.emit(b"\xbe" + elf.to_bytes(4, "little"))
    t.call("lifecycle")
    if elf == RECREATE:
        t.emit("83f801")
        t.rel("0f87", "reject")
        t.rel("0f82", "stock")
        t.restore()
        t.resume(sym("PrimTypedgridLifecycleWindowsAnchor6"))  # same release path as a non-null stock root
        t.at("stock")
        t.restore()
        t.rel("48833d", _pe(sym("PrimTypedgridLifecycleThunkGlobal17")) - 1)  # CMP disp32 precedes the imm8
        t.emit("00")
        t.rel("0f85", _pe(sym("PrimTypedgridLifecycleWindowsAnchor6")))
        t.resume()
    else:
        t.emit("85c0")
        t.rel("0f85", "reject")
        t.restore()
        t.replay(4, 8) if elf == sym("PrimTypedgridLifecycleWindowsAnchor10") else t.replay(3, 7)
    return t.finish()


def install_prim_typedgrid(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    iat = export_iat_rva(EXPORTS[0])
    life_iat = export_iat_rva(EXPORTS[1])
    for elf, original in WINDOWS:
        if read_bytes(_pe(elf), len(bytes.fromhex(original))) != bytes.fromhex(original):
            raise ValueError(f"Unexpected typed-grid entry instructions at ELF {elf:#010x}")
    code, patches = bytearray(), []
    for elf, original in ENTRY_WINDOWS:
        address = scene_code_rva + len(scene_code) + len(code)
        rva = _pe(elf)
        code.extend(entry_thunk(address, elf, rva + len(bytes.fromhex(original)), iat, original))
        patches.append((rva, original, address, b"\xe9"))
    for elf, original in LIFECYCLE_WINDOWS:
        address = scene_code_rva + len(scene_code) + len(code)
        code.extend(lifecycle_thunk(address, elf, life_iat, original))
        patches.append((_pe(elf), original, address, b"\xe9"))
    address = scene_code_rva + len(scene_code) + len(code)
    code.extend(prerender_thunk(address, iat))
    patches.append((_pe(PRERENDER_STORE), PRERENDER_WINDOW, address, b"\xe9"))
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(code)
    return len(patches)
