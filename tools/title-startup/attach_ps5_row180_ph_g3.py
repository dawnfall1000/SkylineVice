"""Checked row-180 G3 buffer cuts and explicit unfinished producer boundaries."""

import struct

from attach_ps5_row188_189 import _Thunk, _pe

EXPORTS = (b"skylinevice_row180_ph_g3_produce", b"skylinevice_row180_ph_g3_edge")

# ELF VA, original CALL, stock target, immediate caller's return, successful rejoin,
# and number of caller-owned stack bytes to discard on the native arm.
PRODUCERS = (
    (0x04249083, "e848c838fe", 0x025D58D0, 0x02998C3E, None, 0),
    (0x042490B2, "e8894a11fd", 0x0135DB40, 0x02998C3E, None, 0),
    (0x02992E58, "e8336bb3fe", 0x014C9990, 0x064D68C7, 0x02992E81, 0x20),
)

# C06 direct table-base references. Pause before table exposure when the native
# lane is populated. These aren't claims that all indexed use has been recovered.
PROBE_EDGES = {
    0x06312BD5: "488d15a4f80d05", 0x06313944: "488d1535eb0d05",
    0x0631EA84: "4c8d35f5390d05", 0x0630EA2E: "488d1d4b3a0e05",
    0x036AE2D7: "488d15a241d407", 0x036AE8C4: "488d0db53bd407",
    0x009355B7: "488d15c2ceab0a", 0x00935BDF: "488d159ac8ab0a",
    0x06312AE1: "488d0da8f90d05", 0x06313C05: "4c8d3d84e80d05",
    0x0630E9BA: "4c8d2dcf3a0e05", 0x0630EDDB: "4c8d2dae360e05",
    0x036A29B6: "488d15d3fad407", 0x036A243B: "488d0d4e00d507",
}
TEMPORAL_EDGES = {
    0x0384BFB0: "488b15f9ff6b08", 0x0384C037: "488b0572ff6b08",
    0x0384C08E: "488b151bff6b08", 0x08CF62E0: "8b05b250a705",
    0x064E0472: "488b3d37bba205",  # stock retirement still tests the guest root
}

# Incomplete: trap only on the selected child return chain, before the next
# original GPU allocation. Foreign callers still enter the original factory.
FRONTIERS = (
    (0x0424912C, "e80fd497fd", 0x01BC6540, 0x02998C3E),
    (0x062FF198, "e8a3738cfb", 0x01BC6540, 0x062FED72),
    (0x06326E95, "e8f63754fd", 0x0386A690, 0x06326315),
    (0x0252F803, "e868fb6e00", 0x02C1F370, 0x064D68C2),
    (0x041EA6DF, "e82cd79dfd", 0x01BC7E10, 0x0252FBEB),
)
TEMPORAL_CONTINUATION = "4883c42048890548915709488b4028488b4018482b0529e3df0b48c1e80489051785dd0b5dc3"
WINDOWS = {
    **{row[0]: row[1] for row in PRODUCERS + FRONTIERS},
    **PROBE_EDGES, **TEMPORAL_EDGES,
    0x02992E5D: TEMPORAL_CONTINUATION,
}


def stock_call(t, target):
    # Install the exact retail return word and preserve all live registers,
    # original stack arguments and flags. No call into a shim return address.
    t.emit("4153")
    t.rel("4c8d1d", t.site + 5)
    t.emit("4c871c24")
    t.resume(target)


def stock_if_foreign(t, return_va):
    t.rel("488d05", _pe(return_va))
    t.emit("48394508")  # CMP [original RBP+8], expected parent return.
    t.rel("0f85", "stock")


def install_row180_ph_g3(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes):
    for va, hex_bytes in WINDOWS.items():
        expected = bytes.fromhex(hex_bytes)
        if read_bytes(_pe(va), len(expected)) != expected:
            raise ValueError(f"G3 original-byte mismatch at ELF {va:08X}")

    iats = dict(zip(("produce", "edge"), map(export_iat_rva, EXPORTS)))
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def begin(va, original):
        addr = base + len(fragment)
        patches.append((_pe(va), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(va), original, iats)

    for va, original, target, parent, rejoin, drop_stack in PRODUCERS:
        t = begin(va, original)
        t.emit(b"\xbe" + struct.pack("<I", va))
        t.emit("488b9424000200004c89f14989d84989e9")  # RDX=spill, RCX=R14, R8=RBX, R9=RBP
        t.image()
        t.call("produce")
        t.emit("83f801")
        t.rel("0f82", "stock")
        t.rel("0f84", "native")
        t.emit("83f803")
        t.rel("0f85", "reject")
        # Allocation failure: return the stock null result to its own continuation.
        t.emit("31c0")
        t.keep_result()
        t.restore()
        t.resume()
        t.at("native")
        t.emit("31c0")
        t.keep_result()
        t.restore()
        if drop_stack:
            t.emit(bytes((0x48, 0x83, 0xc4, drop_stack)))
        t.resume(rejoin)
        t.at("stock")
        t.restore()
        stock_call(t, target)
        fragment.extend(t.finish())

    for va, original in {**PROBE_EDGES, **TEMPORAL_EDGES}.items():
        t = begin(va, original)
        t.emit(b"\xbe" + struct.pack("<I", va))
        t.image()
        t.call("edge")
        t.emit("84c0")
        t.rel("0f84", "reject")
        t.restore()
        t.replay(2 if va == 0x08CF62E0 else 3, len(bytes.fromhex(original)))
        fragment.extend(t.finish())

    for va, original, target, parent in FRONTIERS:
        t = begin(va, original)
        stock_if_foreign(t, parent)
        t.rel("e9", "reject")
        t.at("stock")
        t.restore()
        stock_call(t, target)
        fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
