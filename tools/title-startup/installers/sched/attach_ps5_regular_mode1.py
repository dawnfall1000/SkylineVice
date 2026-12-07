"""Selected-primary arm of the regular callback tail (r33-z1).

After the handoff drain (``0113D58D``) has released the temporary owners (transient mode 0
post-drain), ``RenderRetailRegularCallback`` selects no color of its own: RBX is zero and
the tail falls back to the primary.
r40-g3 correction: this is NOT the mode-1 arm. In transient mode 1 stock ``0113CAE9..CAFF``
selects ``rbx = [0BF1A5C0]``, which is nonnull (``04238D43`` compares ``[E7BBAAC]`` with the
``[BF1A5B8]`` flag stored as 1 at ``04238D3D``; ``04238DFD`` creates the scene color, native
scene attachment 7) and the mode-1 tail renders offscreen into it and composites
(``skylinevice_record_regular_attachments`` mode-1 scene-color arm). The null premise of
r33-z1 rested on the zero store at ``04238EAA`` only; the nonnull store is its other
predecessor ``04238DFD`` (r34-witness-b observed ``[BF1A5C0]`` nonnull)::

    0113D77B  xor edi, edi
    0113D77D  call 064AA3C0          ; SDR: E7BBB58[E7BB968] (null natively)
    0113D782  mov [rbp-0A0h], rax    ; selected color

The tail then binds primary + the stock depth (``[0BF1A5C8]`` / ``[0BF1A428]``),
clears it (native cut ``0113CB41``), rebinds *no* color (``0113D4B7``: ESI 0 from
``r13 = [0BF1A5C0]``) and skips the composition ``02F5F0C0`` at ``0113D1FC`` because
RBX is zero. Three thunks:

* ``0113D77B``: ``skylinevice_regular_primary_color_token(image)`` returns the native
  primary token (stock ``064AA3C0(0)`` result); zero traps (HDR / hook arms).
* ``0113D4B7``: ``skylinevice_regular_attachment_state(image, r13, r14, 3)`` records the
  colorless rebind, then ``mov r13b,[rbp-91h]`` and rejoin ``0113CF44`` exactly like
  phase 2 at ``0113CF1E`` (the depth bind ``0113CF2A..CF3C`` is part of the native record).
* ``0113D1FC``: RBX nonzero rejoins the stock composition path ``0113D201``; RBX zero
  calls ``skylinevice_record_regular_direct_primary(image, tls)`` and rejoins ``0113D218``.

The guard stamps that previously covered ``0114D77D`` and ``0114D4BE`` are removed from
``attach_ps5_arena.py``; a native refusal keeps the focused UD2.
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

_SYMBOLS = {
    "token": b"skylinevice_regular_primary_color_token",
    "direct": b"skylinevice_record_regular_direct_primary",
}
EXPORTS = tuple(_SYMBOLS.values())
# Already exported by attach_ps5_arena.py (phase 0..2 bridges).
_STATE = b"skylinevice_regular_attachment_state"

TLS_INDEX = ANYPS5_TLS_INDEX_RVA  # PE RVA of the title TLS index (same as the D122/D213 bridges)

# (ELF VA, original bytes) of each patch window.
CUTS = (
    (sym("RegularMode1CutsAnchor2"), "31ffe83ecc3605"),            # xor edi,edi ; call 064AA3C0
    (sym("RegularMode1CutsAnchor3"), "b90100000031f6e87de80a00"),  # mov ecx,1 ; xor esi,esi ; call 011EBD40
    (sym("TestRetailRegularOffscreenColorOwner"), "4885db7417"),                # test rbx,rbx ; je 0113D218
)

# Context that proves the ABI and continuations. Never part of a patch window.
ANCHORS = (
    (sym("SaveRetailRegularSelectedColorForPrimaryCompare"), "48899d60ffffff4885db0f845f0c0000"),  # [rbp-A0]=rbx ; je 0113D77B
    (sym("RegularMode1AnchorsAnchor6"), "48898560ffffff4883bd60ffffff00"),    # [rbp-A0]=rax ; cmp
    (sym("RegularMode1AnchorsAnchor7"), "4c8b2d25d7dd0a"),                    # r13 = [0BF1A5C0]
    (sym("RegularMode1AnchorsAnchor8"), "4d85ed0f84a3050000"),                # test r13 ; je 0113D4B7
    (sym("RegularMode1AnchorsAnchor9"), "448aad6fffffff4d85f6"),              # mov r13b,[rbp-91h] ; test r14
    (sym("RegularMode1AnchorsAnchor10"), "803da4e8670d00750e488bbd60ffffff31f6"),  # E7BBAAC ; color ; xor esi
    (sym("RegularMode1AnchorsAnchor11"), "4584ed"),                            # test r13b,r13b (composition join)
)


def install_regular_mode1(scene_code, scene_code_rva, export_iat_rva,
                          app_retarget, read_instructions):
    """Append the three thunks after checking every patch and anchor window."""
    for site, stock in (*ANCHORS, *CUTS):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected regular mode-1 bytes at ELF {site:#010x}")

    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    iats["state"] = export_iat_rva(_STATE)
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []

    def thunk(site, stock):
        entry = base + len(fragment)
        patches.append((_pe(site), stock, entry, b"\xe9"))
        return _Thunk(entry, _pe(site), stock, iats)

    # 0113D77B: selected-color fallback -> native primary token in RAX.
    site, stock = CUTS[0]
    t = thunk(site, stock)
    t.image()
    t.call("token")
    t.emit("4885c0")      # test rax,rax
    t.rel("0f84", "reject")
    t.keep_result()
    t.restore()
    t.resume()            # 0113D782: mov [rbp-0A0h], rax
    fragment.extend(t.finish())

    # 0113D4B7: colorless rebind (phase 3), then the phase-2 continuation.
    site, stock = CUTS[1]
    t = thunk(site, stock)
    t.emit("4c89ee")      # rsi = r13 (rebind color, zero on this arm)
    t.emit("4c89f2")      # rdx = r14 (selected depth)
    t.emit("b903000000")  # ecx = 3
    t.image()
    t.call("state")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    t.emit("448aad6fffffff")  # mov r13b,[rbp-91h] (stock 0113D4C3 / 0113CF23)
    t.resume(sym("BeginRegularUiPrepassState"))
    fragment.extend(t.finish())

    # 0113D1FC: composition when RBX owns a color, else the direct primary write.
    site, stock = CUTS[2]
    t = thunk(site, stock)
    t.emit("4885db")      # test rbx,rbx
    t.rel("0f85", "compose")
    t.emit("65488b042558000000")  # rax = gs:[58h]
    t.rel("8b0d", TLS_INDEX)      # ecx = TLS index
    t.emit("488b34c8")            # rsi = [rax+rcx*8]
    t.emit("4881c640130000")      # rsi += 1340h (title TLS block)
    t.image()
    t.call("direct")
    t.emit("84c0")
    t.rel("0f84", "reject")
    t.restore()
    t.resume(sym("RegularMode1AnchorsAnchor11"))
    t.at("compose")
    t.restore()
    t.resume(sym("RegularMode1AnchorsAnchor10"))
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
