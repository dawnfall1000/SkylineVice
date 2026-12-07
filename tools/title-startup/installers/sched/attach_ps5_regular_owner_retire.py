"""Retirement of the regular callback's temporary color/depth owners (r32-y4).

The transient handoff drain of ``RenderRetailRegularCallback`` (``0113C130``, state
1 -> 2 at ``0113C8E5``) swaps ``0AFAEDF8`` / ``0AFAEE10`` with zero and releases the
two owner shells created by ``05307AC0``::

    0113D5C7  mov dword ptr [r13 + 0x20], 0x80000000
    0113D5CF  call 039CED00           ; color owner destructor   (RDI = owner)
    0113D5D4  mov esi, 0x28 ; mov rdi, r13 ; call 003A4CA0
    0113D5E9  mov dword ptr [r14 + 0x20], 0x80000000
    0113D5F1  call 039CED00           ; depth owner destructor
    0113D5FB  mov rdi, r14 ; ... call 003A4CA0

``039CED00`` forwards ``[owner+8]`` to ``039CED50`` (``lock xadd word [view+0x10]``)
which expects the original title view layout. The native factory result in
``[owner+8]`` is the token of a Rust ``RegularTarget``. Each call is replaced by
``skylinevice_retire_regular_owner(image, owner)``: 1 releases the native target and
skips the stock destructor (the stock shell and its sized delete stay), 0 replays
``039CED00`` for an owner this path does not own, 2 traps.

The third owner path ``0113DB67`` (``[AFAEE08]``) is created only in the
``05307C05`` arm whose factory calls are stamped UD2, so the cell stays null on the
native path and the stock branch at ``0113D606`` is not taken. It is left stock.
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

_SYMBOLS = {"retire": b"skylinevice_retire_regular_owner"}
EXPORTS = tuple(_SYMBOLS.values())

# (ELF VA, original bytes): `call 039CED00` at each drain site.
CUTS = (
    (sym("RegularOwnerRetireCutsAnchor1"), "e82c178902"),  # color owner, RDI = r13
    (sym("RegularOwnerRetireCutsAnchor2"), "e80a178902"),  # depth owner, RDI = r14
)

# Context that proves the ABI and the continuation. Never part of a patch window.
ANCHORS = (
    (sym("RegularOwnerRetireAnchorsAnchor3"), "4c872d6418e709"),                  # xchg [AFAEDF8], r13
    (sym("RegularOwnerRetireAnchorsAnchor4"), "4c89ef41c7452000000080"),          # mov rdi,r13 ; mov dword [r13+20h], 80000000h
    (sym("RegularOwnerRetireAnchorsAnchor5"), "be280000004c89efe8bf7626ff"),      # sized delete of the shell
    (sym("RegularOwnerRetireAnchorsAnchor6"), "4c89f741c7462000000080"),          # mov rdi,r14 ; mov dword [r14+20h], 80000000h
    (sym("RegularOwnerRetireAnchorsAnchor7"), "4c89f7e89d7626ff4885db0f85"),      # sized delete, then test rbx (AFAEE08 path)
    (sym("RegularOwnerRetireAnchorsAnchor8"), "554889e553"),                      # stock owner destructor prologue
    (sym("RegularOwnerRetireAnchorsAnchor9"), "66f00fc15f10"),                    # lock xadd word [rdi+10h], bx
)


def install_regular_owner_retire(scene_code, scene_code_rva, export_iat_rva,
                                 app_retarget, read_instructions):
    """Append both thunks after checking every patch and anchor window."""
    for site, stock in (*ANCHORS, *CUTS):
        expected = bytes.fromhex(stock)
        if read_instructions(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected regular owner retirement bytes at ELF {site:#010x}")

    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []

    for site, stock in CUTS:
        entry = base + len(fragment)
        patches.append((_pe(site), stock, entry, b"\xe9"))
        t = _Thunk(entry, _pe(site), stock, iats)
        t.emit("4889fe")   # RSI = owner shell (RDI)
        t.image()          # RDI = title image
        t.call("retire")
        t.emit("83f801")   # 1 native: skip the stock destructor
        t.rel("0f84", "native")
        t.rel("0f87", "reject")
        t.restore()
        t.replay(1, 5)     # 0: replay `call 039CED00`, then rejoin site + 5
        t.at("native")
        t.restore()
        t.resume()
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
