"""Row 180 post-hair geometry, PE RVA = retail ELF VA + 0x10000.

The bridge takes (image, site ELF VA, original RBP, register spill). The spill
layout is _SAVE's contract and includes the unmodified stock stack arguments.
Status 0 replays stock, 1 substitutes a side-owned operation, 2 takes the stock
null/false result (only when a caller has such a continuation), 3 traps.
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

import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row181_rest import GRID_EXPORT, emit_row181_grid_route
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_ph_g2",)

# state: null-result, allow-AL=0/1, or void native continuation.
# qv exits via the real destructor of the temporary quad vertex shell.
PRODUCERS = (
    (0x02C22A0A, "e891feffff", "pointer"),
    (0x02C22A46, "e865beffff", "pointer"),
    (0x02C22A52, "e829000000", "void"),
    (0x063EF56F, "e8fcfd82fc", "qv"),
    (0x063EF5AE, "e8fdf282fc", "pointer"),
    (0x063EF5BA, "e8c13483fc", "void"),
    (0x02C1BF9B, "e8e0410000", "pointer"),
    (0x02C1BFB0, "e8fb280000", "pointer"),
    (0x02C21182, "e8e9e1ffff", "bool"),
    (0x02C211DE, "e8ad878afe", "pointer"),
    (0x02C21235, "e856878afe", "pointer"),
    (0x02C22ED4, "e8c7f9ffff", "pointer"),
    (0x02C22F04, "e807d0ffff", "pointer"),
    (0x0386A19B, "e8f0040000", "rax"),
    (0x0386A1FC, "e88f040000", "rax"),
    (0x0386A25E, "e82d040000", "rax"),
    (0x0386A2F4, "e897030000", "rax"),
    (0x0386A353, "e838030000", "rax"),
    (0x0386A3B2, "e8d9020000", "rax"),
    (0x0386A455, "e836020000", "rax"),
    (0x0386A4DF, "e8ac010000", "rax"),
    (0x0386A55C, "e8ef000000", "rax"),
    (0x0386A607, "e884000000", "rax"),
    (0x0386A1B5, "e846f535fe", "pointer"),
    (0x0386A216, "e8e5f435fe", "pointer"),
    (0x0386A278, "e883f435fe", "pointer"),
    (0x0386A30F, "e8ecf335fe", "pointer"),
    (0x0386A36E, "e88df335fe", "pointer"),
    (0x0386A3CD, "e82ef335fe", "pointer"),
    (0x0386A46F, "e88cf235fe", "pointer"),
    (0x0386A4F9, "e802f235fe", "pointer"),
    (0x03509410, "e87b05fcfd", "pointer"),
    (0x02C1CC99, "e8e2340000", "pointer"),
    (0x02C1CCD8, "e8d31b0000", "pointer"),
    (0x02C1CF9A, "e8e1310000", "pointer"),
    (0x02C1CFC2, "e8e9180000", "pointer"),
    (0x035095D4, "e837f6e4fd", "void"),
    (0x035095E0, "e82bf6e4fd", "void"),
    (0x03509891, "e8fa00fcfd", "pointer"),
    (0x035098EC, "e89f00fcfd", "pointer"),
    (0x035099DE, "e87d990cff", "void"),
)

# These are original direct RIP-relative loads. RETIRE replays the null load
# after removing the side registry entry. All other listed reads fail closed.
READERS = (
    (0x063F16AF, "488b3d7a679c05"), (0x063F16D5, "488b1d5c679c05"),
    (0x06401D14, "488b0515619b05"), (0x06401D1B, "488b0d16619b05"),
    (0x06491629, "488b05c0e5a805"), (0x06491640, "488b05b1e5a805"),
    (0x06505BE4, "488b1505a0a105"), (0x06505CC7, "488b152a9fa105"),
    (0x0323437D, "488b15d46dcf08"), (0x06349CB5, "488b0d9c14be05"),
    (0x00193013, "488d15264dc20b"), (0x063F2ADF, "4c8d2d5a529c05"),
    (0x063F30F7, "488d15424c9c05"), (0x063F316D, "4c8d2dcc4b9c05"),
    (0x063F5804, "488b0d4d259c05"), (0x063F5812, "488b054f259c05"),
    (0x063F581D, "4c8b0dbc259c05"), (0x063F5835, "488b0d94259c05"),
    (0x063FD524, "488b3d2da89b05"), (0x063FF530, "488b3d21889b05"),
    (0x064004A3, "488d150e799b05"), (0x0640064E, "488b3d03779b05"),
    (0x064049E6, "488d1553339b05"),
    (0x063F1309, "488b3d986a9c05"), (0x063F1326, "488b1d836a9c05"),
    (0x063F13C0, "488b3d596a9c05"), (0x063F13DD, "488b1d446a9c05"),
    (0x06466EE5, "488b05fcafa605"), (0x06466F48, "488b05a1afa605"), (0x06466F86, "488b0563afa605"),
    (0x06468FB8, "488b05298fa605"), (0x0646901B, "488b05ce8ea605"), (0x06469059, "488b05908ea605"),
    (0x064E4CB5, "488b3d2cd29e05"), (0x064E4CC1, "488b3d28d29e05"),
    (0x03160E5F, "488d0d4aeddb08"), (0x031613BE, "488d0debe7db08"),
    (0x031613D3, "488d0dd6e7db08"), (0x031619D7, "488d0dd2e1db08"),
    (0x06505B09, "0fb705b2a0a105"), (0x06505B1B, "488d158ea0a105"), (0x06505B4A, "488d055fa0a105"),
    (0x06505BAA, "0fb70511a0a105"), (0x06505BBC, "488d15ed9fa105"),
    (0x065079D4, "488d0dd581a105"), (0x06507EF3, "488d0db67ca105"),
    (0x06508CDF, "488d0dca6ea105"), (0x065092E7, "488d0dc268a105"),
    (0x035093AB, "488b3da61da208"), (0x0699E707, "488b3d4aca5805"),
    (0x0699E640, "488b1dc1c95805"),
    (0x0699E677, "488b1d82c95805"), (0x0699E6A3, "488b3d56c85805"),
    (0x0699E6BF, "488b3d4ac85805"),
    (0x0021C667, "488b3592e8d00b"), (0x0699E6DB, "488b1d5ec85805"),
    (0x011F5EE4, "488b152550d30a"), (0x011F5F6B, "488b059e4fd30a"),
    (0x011F5FBD, "488b154c4fd30a"), (0x063F5A82, "488b357754b305"),
    (0x06405D7C, "488b357d51b205"),
)
# Inline cuts: native status 1 branches past only the console operation.
# 025D33DE follows stock TLS initialization/conditional prior-shell cleanup.
# 025D34E9 is reached only when the TLS alias flag != -1.
INLINE = (
    (0x025D33DE, "448963544181cd88000000", 0x025D3490),
    (0x025D34E9, "c7435800000000", 0x025D356B),
    (0x0133CD12, "488b04d74889f7", 0x0133CD3F),
    (0x0134F8B4, "4c8b7cd758", 0x0134F931),
    (0x0021C636, "488b44d658", 0x0021C52C),
    (0x026AA1C, "833a01488b4e08", 0x026C1B5),
    (0x024A2612, "488b54d658", 0),
    (0x06349176, "48833dda1fbe0500", 0x06349184),
    # BLAS input producer: keep material/shell null and capacity branches
    # before the first dereference of G2's deliberately null geometry slots.
    (0x06401496, "488b4a08488b5210", 0),
)
RETIRE_CALLS = ((0x064E1AD2, "e8b9aae2fc", "retire"),)
# The four stock loads select two shells but lead to just two shared calls.
# Neither call may replay stock for a side-owned shell until its draw is lowered.
BILLBOARD_CALLS = (
    (0x0634A296, "e8a5021c00", "guard"),  # item +0x58 is present
    (0x0634A2AA, "e85141fbf9", "guard"),  # no item +0x58
)

# Parent ancestry anchors (checked but never overwritten).
ANCHORS = (
    (0x064D4623, "e838e374fc"), (0x064D4662, "e8d9adf1ff"),
    (0x064D469E, "e80d7574fc"), (0x064D6ACA, "e831a674fc"),
    (0x064D7EF6, "e885bea5fc"), (0x02F3401F, "e8ccebceff"),
    (0x02F3406E, "e96d609300"), (0x064D8997, "e8b4f102fd"),
    (0x035095BC, "e86f3471ff"), (0x035095C8, "e8e33771ff"),
    (0x0634A261, "488b3da00dbe05"), (0x0634A27B, "488b3d860dbe05"),
    (0x0634A284, "488b3d750dbe05"), (0x0634A29D, "488b3d5c0dbe05"),
    (0x064013D0, "488b15319cb205"),
    (0x0640143E, "3905a8669b050f8368d6ffff"),  # budget exit -> 063FEAB2
)


def install_row180_ph_g2(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, row181_grid=False):
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []
    iats = {"bridge": export_iat_rva(EXPORTS[0])}
    if row181_grid:
        iats["row181_grid"] = export_iat_rva(GRID_EXPORT)
    for site, raw in ANCHORS:
        if read_bytes(_pe(site), len(raw) // 2).hex() != raw:
            raise ValueError(f"Unexpected row 180 post-hair G2 caller at ELF {site:08x}")
    for site, raw, *action in (*PRODUCERS, *RETIRE_CALLS, *BILLBOARD_CALLS, *READERS, *INLINE):
        expected = bytes.fromhex(raw)
        inline = action and isinstance(action[0], int)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 post-hair G2 bytes at ELF {site:08x}")
        address = base + len(fragment)
        patches.append((_pe(site), raw, address, b"\xe9"))
        t = _Thunk(address, _pe(site), raw, iats)
        if row181_grid:
            if site == 0x025D33DE:
                emit_row181_grid_route(t, 0, 0x025D3490)
            elif site == 0x025D34E9:
                emit_row181_grid_route(t, 1, 0x025D356B)
        t.image()
        t.emit(b"\xbe" + struct.pack("<I", site))
        # RSI=site; RDX=RBP; RCX=_SAVE spill; R8=RBX; R9=R15.
        t.emit("4889ea488b8c24000200004989d84d89f9")
        t.call("bridge")
        t.emit("85c0")
        t.rel("0f84", "stock")
        if inline:
            if action[0]:
                t.emit("83f801")
                t.rel("0f85", "reject")
                t.restore()
                t.resume(action[0])
            else:
                t.rel("e9", "reject")
        elif action == ["guard"] or not action:
            t.rel("e9", "reject")
        else:
            mode = action[0]
            t.emit("83f801")
            t.rel("0f84", "success")
            if mode not in ("void", "retire"):
                t.emit("83f802")
                t.rel("0f84", "failure")
            t.rel("e9", "reject")
            t.at("success")
            t.restore()
            if mode == "bool":
                t.emit("b801000000")
            elif mode not in ("void", "retire", "rax"):
                t.emit("31c0")
            t.resume()
            if mode not in ("void", "retire"):
                t.at("failure")
                t.restore()
                t.emit("31c0")
                t.resume()
        t.at("stock")
        t.restore()
        if inline:
            t.replay()
        elif action:
            replay = _StockCall(t.base + len(t.code))
            replay.stock_call(site, t.original)
            t.emit(replay.code)
        else:
            t.replay(3, len(expected))
        fragment.extend(t.finish())
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
