"""Attach the native read at the retail TXD raw scatter producer."""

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


from installers.symbols import pe_sym, sym
import struct

from installers.prim.attach_ps5_txd_views import _RESTORE, _SAVE


EXPORT = b"skylinevice_read_startup_texture_scatter"
_SITE = sym("TxdScatterSite")
_MOUNT_VTABLE = sym("TxdScatterMountVtable")
_NODE_COMPLETION = sym("TxdScatterNodeCompletion")
_COUNT_TEST = "41837b6000"
_ORIGINAL = _COUNT_TEST + "745a"

# RVAs here include the PE's 0x10000 bias relative to the retail ELF.
# Stock CPU completion for a completed scatter job: callback, mounted handle
# release when owned, and slot fields cleared. The internal branches all
# stay within this copy or land at its end.
_CALLBACK_RVA = pe_sym("SelectRetailStartupTxdScatterCompletion")
_CALLBACK = bytes.fromhex(
    "41837e6000498b4630498b7e38740e498b7650498b5610498b4e18eb06"
    "31f631d231c94531c0ffd041803e007511498b7e58498b7628488b07"
    "ff909800000049c74628ffffffff49c7462000000000"
)

# Stock free-job ring enqueue. Its external destinations are the final
# five-byte load and the instruction just after it, both joined below.
_RECYCLE_RVA = pe_sym("RecycleRetailStartupTxdScatterRingSlot")
_RECYCLE = bytes.fromhex(
    "418b842410e31100418b94240ce3110029d0418b942408e3110039d07372"
    "418b842410e31100ffca498bb42418e3110089c721d78b34be39c67511"
    "8d7001f0410fb1b42410e3110075deeb27418b842410e3110073d2418b"
    "94240ce31100488b74242029d0418b942408e3110039d072adeb1d498b"
    "bc2420e3110021d0890c87498b8c2418e31100873481488b742420"
)


def install_txd_scatter(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    """Append the hook after checking its stock completion and rejoin bytes."""
    for rva, expected in (
        (_CALLBACK_RVA, _CALLBACK),
        (_RECYCLE_RVA, _RECYCLE),
        (_NODE_COMPLETION, bytes.fromhex("b00186878a000000c3")),
        # Stock stream ID -> mounted token and store range table.
        (pe_sym("TxdScatterTxdScatterAnchor12"), bytes.fromhex("488b15f074120e")),
        (pe_sym("TxdScatterTxdScatterAnchor13"), bytes.fromhex("0fb73d1781120e488b0d0881120e")),
        # Producer resolves the member's mount slot and packs that same token.
        (pe_sym("TxdScatterTxdScatterAnchor14"), bytes.fromhex("488b0db720c70589f2c1ea100fb70139c2")),
        (pe_sym("TxdScatterTxdScatterAnchor15"), bytes.fromhex("418974150c")),
        (pe_sym("TranslateRetailStartupTxdMountedPhysicalOffset"), bytes.fromhex("ff90000200004c8b9c24800000004c01f04889442450")),
        (pe_sym("TxdScatterTxdScatterAnchor17"), bytes.fromhex("4c8b54244885c00f841d020000")),
        (pe_sym("TxdScatterTxdScatterAnchor18"), bytes.fromhex("488b8424b00000004531e44c8d3c18")),
        (pe_sym("DispatchRetailStartupTxdUntransformedScatter"), bytes.fromhex("418b42244c8b642438488b742420")),
        (pe_sym("TxdScatterTxdScatterAnchor20"), bytes.fromhex("8b44242c4531ff39c1410f44c74531f68944242c")),
        (pe_sym("TxdScatterTxdScatterAnchor21"), bytes.fromhex("4531f6c744243400000000")),
    ):
        if read_bytes(rva, len(expected)) != expected:
            raise ValueError(f"Unexpected TXD scatter instructions at {rva:#x}")

    start = scene_code_rva + len(scene_code)
    code = bytearray(_SAVE)
    branches = []
    labels = {}

    def emit(hex_bytes):
        code.extend(bytes.fromhex(hex_bytes))

    def relative(opcode, target):
        emit(opcode)
        branches.append((len(code), target))
        code.extend(b"\0" * 4)

    def guard(test, condition="0f85"):
        emit(test)
        relative(condition, "stock")

    # _SAVE keeps R11/R10 at +0/+8 of the saved unaligned stack and
    # the original title frame at +0xd0. Preserve the stock branch's live
    # inputs, including AVX, when the native reader declines the request.
    emit("488b8424000200004c8b184c8b50084805d0000000")
    guard("4c3b9880000000")  # job == title frame's job
    guard("4c3b5048")  # current stock batch
    guard("41837b6000", "0f84")  # stock zero-span arm
    guard("4983bb7801000000")  # no transformed chunks or earlier submits for this job
    guard("4183bb8001000000")
    guard("41837a0c00")  # queued commands
    guard("41837a2400")  # queued completion tokens
    guard("4183ba2804000000")  # pending secondary scatter
    emit("488b5038")  # stock worker / completion queue owner
    guard("83ba9c63120000")  # earlier submitted stock completion batches
    guard("83783000", "0f84")  # real packed free-job token
    emit("498b4b58")
    guard("4885c9", "0f84")
    relative("488d15", _MOUNT_VTABLE)  # lea rdx, [rip + mount vtable]
    guard("483911")
    relative("488d15", _NODE_COMPLETION)
    guard("49395330")
    emit("488b7058")  # physical file object already resolved by the title
    guard("4885f6", "0f8e")  # null and the stock -1 sentinel
    emit("498b7b38")  # node
    emit("488b5050")  # physical offset after the mount translation
    emit("4c89d9")  # job owns the mounted token, mount, and runtime span count
    emit("4c8b80b00000004d8d4418f8")  # ordered {destination, length} rows
    relative("4c8d0d", 0)  # relocated image base for the title's live store and mount tables
    emit("c5f877")
    relative("ff15", export_iat_rva)
    emit("83f8ff")
    relative("0f84", "stock")

    # Claim the genuine stock CPU completion only after all real spans have
    # completed and the bank has retired the receipt. An admitted failure
    # must leave the job in place, especially if IOCP still owns a lease.
    emit("85c0")
    relative("0f8e", "failure")
    emit("488b9424000200004881c2d00000004c8b9a80000000")
    emit("413b4360")
    relative("0f85", "failure")
    emit("4c8b62384d89de")  # r12 = worker, r14 = job
    code.extend(_CALLBACK)
    emit("488b9424000200008b8a00010000")  # ecx = original [rsp+0x30]

    # The stock ring's two frame-RSI loads are immaterial here: no path in
    # its retry loop reads that value and the rejoin reloads the real RSI.
    recycle = bytearray(_RECYCLE)
    for rva in (sym("TxdScatterTxdScatterSite6"), sym("TxdScatterTxdScatterSite7")):
        offset = rva - _RECYCLE_RVA
        assert recycle[offset:offset + 5] == bytes.fromhex("488b742420")
        recycle[offset:offset + 5] = b"\x90" * 5
    code.extend(recycle)

    code.extend(_RESTORE)
    # Slot is now reusable, so read only the still-owned worker frame.
    # +0x178/+0x17c were proven zero while the job was still ours.
    emit("4c8b642438488b7424208b4c24303b4c2434")
    relative("0f84", sym("TxdScatterTxdScatterSite8"))
    relative("e9", sym("TxdScatterTxdScatterSite9"))

    labels["failure"] = start + len(code)
    code.extend(_RESTORE)
    emit("cd410f0b")  # original APR read failure trap, no callback or recycle

    labels["stock"] = start + len(code)
    code.extend(_RESTORE)
    emit(_COUNT_TEST)
    relative("0f84", sym("TxdScatterTxdScatterSite10"))
    relative("e9", sym("TxdScatterTxdScatterSite11"))

    for at, target in branches:
        target_rva = labels[target] if isinstance(target, str) else target
        struct.pack_into("<i", code, at, target_rva - start - at - 4)
    app_retarget(_SITE, _ORIGINAL, start, b"\xe9")
    scene_code.extend(code)
