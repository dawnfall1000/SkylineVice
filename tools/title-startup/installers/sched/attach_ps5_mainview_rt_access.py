"""Redirect only MainView's call to 064137D0, leaving 011F3BA1 and 03163ED5 intact."""

import struct

from installers.symbols import PE_BIAS, sym


def install_mainview_rt_access(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    site = sym("MainViewRtAccessCall") + PE_BIAS
    target = 0x064137D0 + PE_BIAS
    weak = sym("ThirdFinishWeakCell") + PE_BIAS
    original = b"\xe8" + struct.pack("<i", target - (site + 5))
    if read_instructions(site, 5) != original:
        raise ValueError(f"Unexpected MainView RT access call at RVA {site:#010x}")
    if read_instructions(target, 6) != bytes.fromhex("554889e54157"):
        raise ValueError(f"Unexpected MainView RT access target at RVA {target:#010x}")
    if read_instructions(weak, 8) != bytes(8):
        raise ValueError(f"Expected null MainView RT weak callback at RVA {weak:#010x}")

    # Keep the original CALL return address. 0369F8A2 discards RAX, so the
    # bridge can check the native status before returning to that continuation.
    start = scene_code_rva + len(scene_code)
    iat = export_iat_rva(b"skylinevice_mainview_rt_access")
    code = (
        b"\x48\x8d\x3d" + struct.pack("<i", -(start + 7))  # RDI = image base
        + bytes.fromhex("4883ec08ff15") + struct.pack("<i", iat - (start + 17))
        + bytes.fromhex("4883c40883f80174020f0bc3")  # restore RSP, return only on 1
    )
    app_retarget(site, original.hex(), start, b"\xe8")
    scene_code.extend(code)
    return 1
