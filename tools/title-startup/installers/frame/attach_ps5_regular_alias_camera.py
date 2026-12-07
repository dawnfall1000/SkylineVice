"""Alternate post-clear camera arm of the regular callback (r54-q1).

Stock ``RenderRetailRegularCallback`` (ELF)::

    0113CCD9  mov  rdi, [0DCCA198]   ; camera-list alias (0196055C publishes it)
    0113CCE0  test rdi, rdi
    0113CCE3  je   0113CCF3
    0113CCE5  add  rdi, 10h
    0113CCE9  mov  esi, 1
    0113CCEE  call 00136AE0          ; ActivateCameraForRendererWorker(camera, 1)
    0113CCF3  test r13b, r13b

The native selected-attachment clear (cut ``0113CB41``) rejoins at ``0113CCD9``.
r53w1-cold1 reached the old UD2 stamp here with ``rdi=[0DCCA198]+0x10, esi=1``.

One thunk at ``0113CCEE``: ``skylinevice_admit_regular_alias_camera(image, tls,
camera, mode)`` checks the alias identity (vptr ``0A2EA158``), the admitted
regular frame, the null legacy context and selector bytes, and the weak
overrides. True replays the original ``call 00136AE0`` (the same stock CPU
helper ``0113D1EE`` already calls unpatched) and rejoins ``0113CCF3``; false
keeps a focused UD2. The guard stamp for ``0114CCEE`` in ``attach_ps5_arena.py``
is removed in the same change.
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


from installers.symbols import ANYPS5_TLS_INDEX_RVA, sym
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {"admit": b"skylinevice_admit_regular_alias_camera"}
EXPORTS = tuple(_SYMBOLS.values())

TLS_INDEX = ANYPS5_TLS_INDEX_RVA  # PE RVA of the title TLS index (same as the D1FC bridge)

CUT = (sym("RegularAliasCameraCutAnchor4"), "e8ed9dfffe")  # call 00136AE0
ACTIVATE = sym("ActivateCameraForRendererWorker")
REJOIN = sym("RegularAliasCameraRejoin")

# Context that proves the ABI and the continuation. Never part of a patch window.
ANCHORS = (
    (sym("RegularAliasCameraAnchorsAnchor5"), "488b3db8d4b80c4885ff740e4883c710be01000000"),  # alias load .. esi=1
    (sym("RegularAliasCameraRejoin"), "4584ed"),                                    # test r13b,r13b
    (sym("RegularAliasCameraAnchorsAnchor7"), "488b3c08e8ed98fffe"),                        # selected camera, same helper
    (sym("ActivateCameraForRendererWorker"), "554889e5"),                                  # helper prologue (stock)
)


def install_regular_alias_camera(scene_code, scene_code_rva, export_iat_rva,
                                 app_retarget, read_instructions):
    """Append the 0113CCEE thunk after checking the cut and anchor windows."""
    for site, stock in (*ANCHORS, CUT):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected regular alias camera bytes at ELF {site:#010x}")

    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    site, stock = CUT
    entry = scene_code_rva + len(scene_code)
    t = _Thunk(entry, _pe(site), stock, iats)
    # sysv64(image, tls, camera, mode): RDX = stock RDI, ECX = stock ESI.
    t.emit("4889fa")                # mov rdx, rdi
    t.emit("89f1")                  # mov ecx, esi
    t.emit("65488b042558000000")    # mov rax, gs:[58h]
    t.emit("448b05")                # mov r8d, [rip + TLS index]
    t.fixups.append((len(t.code), TLS_INDEX))
    t.emit(b"\0" * 4)
    t.emit("4a8b34c0")              # mov rsi, [rax + r8*8]
    t.emit("4881c640130000")        # add rsi, 1340h (title TLS block)
    t.image()
    t.call("admit")
    t.emit("84c0")                  # test al, al
    t.rel("0f84", "reject")
    t.restore()
    # Relocated original `call 00136AE0; jmp 0113CCF3` (return_words gives it
    # the original ELF return word after all installers ran).
    t.replay(1, 5)
    fragment = t.finish()
    app_retarget(_pe(site), stock, entry, b"\xe9")
    scene_code.extend(fragment)
