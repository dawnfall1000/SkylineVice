"""Replace the 062FDC60 weathering tile access routine at its shared entry."""

import struct

from installers.symbols import PE_BIAS, sym


PROLOGUE = "554889e54156"
CLASSIFIER = b"skylinevice_weathering_classifier"


def install_weathering_tile_access(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    site = sym("WeatheringTileAccessEntry") + PE_BIAS
    weak = sym("ThirdFinishWeakCell") + PE_BIAS
    if read_instructions(site, 6) != bytes.fromhex(PROLOGUE):
        raise ValueError(f"Unexpected weathering tile access entry at RVA {site:#010x}")
    if read_instructions(weak, 8) != bytes(8):
        raise ValueError(f"Expected null weathering weak callback at RVA {weak:#010x}")

    # Both callers (0633BFDD, 0315EA39) discard RAX. The classifier receives
    # the mapped image and entry addresses, plus zero in EDX. Keep the guest
    # return word in place and align RSP for the SysV call.
    start = scene_code_rva + len(scene_code)
    iat = export_iat_rva(CLASSIFIER)
    code = (
        b"\x48\x8d\x3d" + struct.pack("<i", -(start + 7))
        + b"\x48\x8d\x35" + struct.pack("<i", site - (start + 14))
        + bytes.fromhex("31d24883ec08ff15") + struct.pack("<i", iat - (start + 26))
        + bytes.fromhex("4883c40883f80174020f0bc3")  # restore RSP, return only on 1
    )
    app_retarget(site, PROLOGUE, start, b"\xe9")
    scene_code.extend(code)
    return 1
