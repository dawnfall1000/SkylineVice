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

from installers.symbols import sym
import struct

from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row181_rest import GRID_EXPORT, emit_row181_grid_route
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_ph_g2",)

# state: null-result, allow-AL=0/1, or void native continuation.
# qv exits via the real destructor of the temporary quad vertex shell.
PRODUCERS = (
    (sym("Row180PhG2Pointer9"), "e891feffff", "pointer"),
    (sym("Row180PhG2Pointer10"), "e865beffff", "pointer"),
    (sym("Row180PhG2Void"), "e829000000", "void"),
    (sym("Row180PhG2ProducersAnchor4"), "e8fcfd82fc", "qv"),
    (sym("Row180PhG2Pointer24"), "e8fdf282fc", "pointer"),
    (sym("Row180PhG2Void5"), "e8c13483fc", "void"),
    (sym("Row180PhG2Pointer"), "e8e0410000", "pointer"),
    (sym("Row180PhG2Pointer2"), "e8fb280000", "pointer"),
    (sym("Row180PhG2Bool"), "e8e9e1ffff", "bool"),
    (sym("Row180PhG2Pointer7"), "e8ad878afe", "pointer"),
    (sym("Row180PhG2Pointer8"), "e856878afe", "pointer"),
    (sym("Row180PhG2Pointer11"), "e8c7f9ffff", "pointer"),
    (sym("Row180PhG2Pointer12"), "e807d0ffff", "pointer"),
    (sym("Row180PhG2ProducersAnchor14"), "e8f0040000", "rax"),
    (sym("Row180PhG2ProducersAnchor15"), "e88f040000", "rax"),
    (sym("Row180PhG2ProducersAnchor16"), "e82d040000", "rax"),
    (sym("Row180PhG2ProducersAnchor17"), "e897030000", "rax"),
    (sym("Row180PhG2ProducersAnchor18"), "e838030000", "rax"),
    (sym("Row180PhG2ProducersAnchor19"), "e8d9020000", "rax"),
    (sym("Row180PhG2ProducersAnchor20"), "e836020000", "rax"),
    (sym("Row180PhG2ProducersAnchor21"), "e8ac010000", "rax"),
    (sym("Row180PhG2ProducersAnchor22"), "e8ef000000", "rax"),
    (sym("Row180PhG2ProducersAnchor23"), "e884000000", "rax"),
    (sym("Row180PhG2Pointer16"), "e846f535fe", "pointer"),
    (sym("Row180PhG2Pointer17"), "e8e5f435fe", "pointer"),
    (sym("Row180PhG2Pointer18"), "e883f435fe", "pointer"),
    (sym("Row180PhG2Pointer19"), "e8ecf335fe", "pointer"),
    (sym("Row180PhG2Pointer20"), "e88df335fe", "pointer"),
    (sym("Row180PhG2Pointer21"), "e82ef335fe", "pointer"),
    (sym("Row180PhG2Pointer22"), "e88cf235fe", "pointer"),
    (sym("Row180PhG2Pointer23"), "e802f235fe", "pointer"),
    (sym("Row180PhG2Pointer13"), "e87b05fcfd", "pointer"),
    (sym("Row180PhG2Pointer3"), "e8e2340000", "pointer"),
    (sym("Row180PhG2Pointer4"), "e8d31b0000", "pointer"),
    (sym("Row180PhG2Pointer5"), "e8e1310000", "pointer"),
    (sym("Row180PhG2Pointer6"), "e8e9180000", "pointer"),
    (sym("Row180PhG2Void2"), "e837f6e4fd", "void"),
    (sym("Row180PhG2Void3"), "e82bf6e4fd", "void"),
    (sym("Row180PhG2Pointer14"), "e8fa00fcfd", "pointer"),
    (sym("Row180PhG2Pointer15"), "e89f00fcfd", "pointer"),
    (sym("Row180PhG2Void4"), "e87d990cff", "void"),
)

# These are original direct RIP-relative loads. RETIRE replays the null load
# after removing the side registry entry. All other listed reads fail closed.
READERS = (
    (sym("Row180PhG2ReadersAnchor42"), "488b3d7a679c05"), (sym("Row180PhG2ReadersAnchor43"), "488b1d5c679c05"),
    (sym("Row180PhG2ReadersAnchor44"), "488b0515619b05"), (sym("Row180PhG2ReadersAnchor45"), "488b0d16619b05"),
    (sym("Row180PhG2ReadersAnchor46"), "488b05c0e5a805"), (sym("Row180PhG2ReadersAnchor47"), "488b05b1e5a805"),
    (sym("Row180PhG2ReadersAnchor48"), "488b1505a0a105"), (sym("Row180PhG2ReadersAnchor49"), "488b152a9fa105"),
    (sym("Row180PhG2ReadersAnchor50"), "488b15d46dcf08"), (sym("Row180PhG2ReadersAnchor51"), "488b0d9c14be05"),
    (sym("Row180PhG2ReadersAnchor52"), "488d15264dc20b"), (sym("Row180PhG2ReadersAnchor53"), "4c8d2d5a529c05"),
    (sym("Row180PhG2ReadersAnchor54"), "488d15424c9c05"), (sym("Row180PhG2ReadersAnchor55"), "4c8d2dcc4b9c05"),
    (sym("Row180PhG2ReadersAnchor56"), "488b0d4d259c05"), (sym("Row180PhG2ReadersAnchor57"), "488b054f259c05"),
    (sym("Row180PhG2ReadersAnchor58"), "4c8b0dbc259c05"), (sym("Row180PhG2ReadersAnchor59"), "488b0d94259c05"),
    (sym("Row180PhG2ReadersAnchor60"), "488b3d2da89b05"), (sym("Row180PhG2ReadersAnchor61"), "488b3d21889b05"),
    (sym("Row180PhG2ReadersAnchor62"), "488d150e799b05"), (sym("Row180PhG2ReadersAnchor63"), "488b3d03779b05"),
    (sym("Row180PhG2ReadersAnchor64"), "488d1553339b05"),
    (sym("Row180PhG2ReadersAnchor65"), "488b3d986a9c05"), (sym("Row180PhG2ReadersAnchor66"), "488b1d836a9c05"),
    (sym("Row180PhG2ReadersAnchor67"), "488b3d596a9c05"), (sym("Row180PhG2ReadersAnchor68"), "488b1d446a9c05"),
    (sym("Row180PhG2ReadersAnchor69"), "488b05fcafa605"), (sym("Row180PhG2ReadersAnchor70"), "488b05a1afa605"), (sym("Row180PhG2ReadersAnchor71"), "488b0563afa605"),
    (sym("Row180PhG2ReadersAnchor72"), "488b05298fa605"), (sym("Row180PhG2ReadersAnchor73"), "488b05ce8ea605"), (sym("Row180PhG2ReadersAnchor74"), "488b05908ea605"),
    (sym("Row180PhG2ReadersAnchor75"), "488b3d2cd29e05"), (sym("Row180PhG2ReadersAnchor76"), "488b3d28d29e05"),
    (sym("Row180PhG2ReadersAnchor77"), "488d0d4aeddb08"), (sym("Row180PhG2ReadersAnchor78"), "488d0debe7db08"),
    (sym("Row180PhG2ReadersAnchor79"), "488d0dd6e7db08"), (sym("Row180PhG2ReadersAnchor80"), "488d0dd2e1db08"),
    (sym("Row180PhG2ReadersAnchor81"), "0fb705b2a0a105"), (sym("Row180PhG2ReadersAnchor82"), "488d158ea0a105"), (sym("Row180PhG2ReadersAnchor83"), "488d055fa0a105"),
    (sym("Row180PhG2ReadersAnchor84"), "0fb70511a0a105"), (sym("Row180PhG2ReadersAnchor85"), "488d15ed9fa105"),
    (sym("Row180PhG2ReadersAnchor86"), "488d0dd581a105"), (sym("Row180PhG2ReadersAnchor87"), "488d0db67ca105"),
    (sym("Row180PhG2ReadersAnchor88"), "488d0dca6ea105"), (sym("Row180PhG2ReadersAnchor89"), "488d0dc268a105"),
    (sym("Row180PhG2ReadersAnchor90"), "488b3da61da208"), (sym("Row180PhG2ReadersAnchor91"), "488b3d4aca5805"),
    (sym("Row180PhG2ReadersAnchor92"), "488b1dc1c95805"),
    (sym("Row180PhG2ReadersAnchor93"), "488b1d82c95805"), (sym("Row180PhG2ReadersAnchor94"), "488b3d56c85805"),
    (sym("Row180PhG2ReadersAnchor95"), "488b3d4ac85805"),
    (sym("Row180PhG2ReadersAnchor96"), "488b3592e8d00b"), (sym("Row180PhG2ReadersAnchor97"), "488b1d5ec85805"),
    (sym("Row180PhG2ReadersAnchor98"), "488b152550d30a"), (sym("Row180PhG2ReadersAnchor99"), "488b059e4fd30a"),
    (sym("Row180PhG2ReadersAnchor100"), "488b154c4fd30a"), (sym("Row180PhG2ReadersAnchor101"), "488b357754b305"),
    (sym("Row180PhG2ReadersAnchor102"), "488b357d51b205"),
)
# Inline cuts: native status 1 branches past only the console operation.
# 025D33DE follows stock TLS initialization/conditional prior-shell cleanup.
# 025D34E9 is reached only when the TLS alias flag != -1.
INLINE = (
    (sym("Row180PhG2InlineAnchor103"), "448963544181cd88000000", sym("Row181RestRow181RestAnchor106")),
    (sym("Row180PhG2InlineAnchor105"), "c7435800000000", sym("Row181RestRow181RestAnchor108")),
    (sym("SelectFrameFeedbackMappedRoot"), "488b04d74889f7", sym("Row180PhG2InlineSite108")),
    (sym("Row180PhG2InlineAnchor109"), "4c8b7cd758", sym("Row180BillboardReadersBindAnchor3")),
    (sym("Row180PhG2InlineAnchor111"), "488b44d658", sym("Row180PhG2InlineSite112")),
    (sym("Row180PhG2InlineAnchor113"), "833a01488b4e08", sym("Row180PhG2InlineSite114")),
    (sym("Row180PhG2InlineAnchor115"), "488b54d658", 0),
    (sym("Row180PhG2InlineAnchor116"), "48833dda1fbe0500", sym("Row180PhG2InlineSite117")),
    # BLAS input producer: keep material/shell null and capacity branches
    # before the first dereference of G2's deliberately null geometry slots.
    (sym("ReadBillboard32BlasGeometryChildren"), "488b4a08488b5210", 0),
)
RETIRE_CALLS = ((sym("Row180PhG2Retire"), "e8b9aae2fc", "retire"),)
# The four stock loads select two shells but lead to just two shared calls.
# Neither call may replay stock for a side-owned shell until its draw is lowered.
BILLBOARD_CALLS = (
    (sym("EmitBillboardMaterialModePacket"), "e8a5021c00", "guard"),  # item +0x58 is present
    (sym("EmitBillboardMeshDraw"), "e85141fbf9", "guard"),  # no item +0x58
)

# Parent ancestry anchors (checked but never overwritten).
ANCHORS = (
    (sym("Row180PhG2AnchorsAnchor122"), "e838e374fc"), (sym("call_initialize_unit_quad_geometry"), "e8d9adf1ff"),
    (sym("Row180PhG2AnchorsAnchor124"), "e80d7574fc"), (sym("Row180PhG2AnchorsAnchor125"), "e831a674fc"),
    (sym("Row180PhG2AnchorsAnchor126"), "e885bea5fc"), (sym("Row180PhG2AnchorsAnchor127"), "e8ccebceff"),
    (sym("Row180PhG2AnchorsAnchor128"), "e96d609300"), (sym("Row180PhG2AnchorsAnchor129"), "e8b4f102fd"),
    (sym("Row180PhG2AnchorsAnchor130"), "e86f3471ff"), (sym("Row180PhG2AnchorsAnchor131"), "e8e33771ff"),
    (sym("Row180PhG2AnchorsAnchor132"), "488b3da00dbe05"), (sym("Row180PhG2AnchorsAnchor133"), "488b3d860dbe05"),
    (sym("Row180PhG2AnchorsAnchor134"), "488b3d750dbe05"), (sym("Row180PhG2AnchorsAnchor135"), "488b3d5c0dbe05"),
    (sym("LoadBillboard32ShellForRayScene"), "488b15319cb205"),
    (sym("Row180PhG2AnchorsAnchor137"), "3905a8669b050f8368d6ffff"),  # budget exit -> 063FEAB2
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
            if site == sym("Row180PhG2InlineAnchor103"):
                emit_row181_grid_route(t, 0, sym("Row181RestRow181RestAnchor106"))
            elif site == sym("Row180PhG2InlineAnchor105"):
                emit_row181_grid_route(t, 1, sym("Row181RestRow181RestAnchor108"))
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
