"""Checked hooks for the typed and structured buffers of the row 179 display grid."""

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

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_nested_display_grid_buffer"
_RETIRE = b"skylinevice_retire_nested_display_grid_buffer"
_CHECK = b"skylinevice_check_nested_display_grid_read"
EXPORTS = (_PREPARE, _RETIRE, _CHECK)

# Root call and store, view call and store, then root and view cleanup loads.
_MEMBERS = (
    ((0x025D4FA8, "e8230900004883c42048890500a7df08"), (0x025D5204, "e83789d8fe48890528a5df08"),
     (0x0386594C, "488b3d659db607"), (0x0386579C, "488b3d959fb607")),
    ((0x025D4FDE, "e8ed0800004883c420488905d2a6df08"), (0x025D5228, "e81389d8fe4889050ca5df08"),
     (0x03865967, "488b3d529db607"), (0x038657B7, "488b3d829fb607")),
    ((0x025D5013, "e8b80800004883c42048890575a6df08"), (0x025D524C, "e8ef88d8fe488905c0a4df08"),
     (0x038658E0, "488b3db19db607"), (0x03865730, "488b3de19fb607")),
    ((0x025D5048, "e8830800004883c42048890548a6df08"), (0x025D5270, "e8cb88d8fe488905a4a4df08"),
     (0x038658FB, "488b3d9e9db607"), (0x0386574B, "488b3dce9fb607")),
    ((0x025D507D, "e84e0800004883c4204889053ba6df08"), (0x025D52B8, "e88388d8fe48890584a4df08"),
     (0x03865982, "488b3d3f9db607"), (0x038657D2, "488b3d6f9fb607")),
    ((0x025D50B2, "e8190800004883c4204889050ea6df08"), (0x025D52DC, "e85f88d8fe48890568a4df08"),
     (0x0386599D, "488b3d2c9db607"), (0x038657ED, "488b3d5c9fb607")),
    ((0x025D50E7, "e8e40700004883c420488905e1a5df08"), (0x025D5300, "e83b88d8fe4889054ca4df08"),
     (0x038659B8, "488b3d199db607"), (0x03865808, "488b3d499fb607")),
    ((0x025D4DAC, "e81f0b00004883c420488905c4a8df08"), (0x025D5198, "e8a389d8fe4889055ca5df08"),
     (0x0386588F, "488b3dea9db607"), (0x038656DF, "488b3d1aa0b607")),
    ((0x025D4DE4, "e8e70a00004883c42048890584a8df08"), (0x025D51BC, "e87f89d8fe48890530a5df08"),
     (0x03865874, "488b3dfd9db607"), (0x038656C4, "488b3d2da0b607")),
    ((0x025D4E1C, "e8af0a00004883c4204889055ca8df08"), (0x025D5174, "e8c789d8fe48890588a5df08"),
     (0x038658AA, "488b3dd79db607"), (0x038656FA, "488b3d07a0b607")),
    ((0x025D4E54, "e8770a00004883c4204889052ca8df08"), (0x025D5150, "e8eb89d8fe488905b4a5df08"),
     (0x038658C5, "488b3dc49db607"), (0x03865715, "488b3df49fb607")),
    ((0x025D4E8C, "e83f0a00004883c42048890514a8df08"), (0x025D51E0, "e85b89d8fe48890544a5df08"),
     (0x03865931, "488b3d789db607"), (0x03865781, "488b3da89fb607")),
    ((0x025D4EC4, "e8070a00004883c420488905d4a7df08"), (0x025D5294, "e8a788d8fe48890588a4df08"),
     (0x03865916, "488b3d8b9db607"), (0x03865766, "488b3dbb9fb607")),
    ((0x025D4EFC, "e8cf0900004883c420488905d4a7df08"), (0x025D536D, "e8ce87d8fe488905e7a3df08"),
     (0x038659D3, "488b3d069db607"), (0x03865823, "488b3d369fb607")),
    ((0x025D4F34, "e8970900004883c420488905a4a7df08"), (0x025D5324, "e81788d8fe48890538a4df08"),
     (0x038659EE, "488b3df39cb607"), (0x0386583E, "488b3d239fb607")),
    ((0x025D4F6C, "e85f0900004883c42048890574a7df08"), (0x025D5348, "e8f387d8fe4889051ca4df08"),
     (0x03865A09, "488b3de09cb607"), (0x03865859, "488b3d109fb607")),
)

_READS = (
    (0x062ADA77, "488b15ba1c1205", 0, True),
    (0x062ADC5B, "488b15d61a1205", 0, True),
    (0x062ABF14, "488b1525381205", 1, True),
    (0x062ADADB, "488b155e1c1205", 1, True),
    (0x062ADCBF, "488b157a1a1205", 1, True),
    (0x062AC29B, "488b1576341205", 2, True),
    (0x062AC63B, "488b15d6301205", 2, True),
    (0x062ACB0B, "488b15062c1205", 2, True),
    (0x062ACFCA, "488b1547271205", 2, True),
    (0x062AD49C, "488b1575221205", 2, True),
    (0x062AF93F, "488b15d2fd1105", 2, True),
    (0x062AC703, "488b1516301205", 3, True),
    (0x062ACBD3, "488b15462b1205", 3, True),
    (0x062AD092, "488b1587261205", 3, True),
    (0x062AD564, "488b15b5211205", 3, True),
    (0x062AD9AF, "488b156a1d1205", 3, True),
    (0x062ADD23, "488b15f6191205", 3, True),
    (0x062ADDEB, "488b1556191205", 4, True),
    (0x062ADE4F, "488b15fa181205", 5, True),
    (0x062ADEB3, "488b159e181205", 6, True),
    (0x062AE5BA, "4c8b2517111205", 6, False),
    (0x062AC952, "488b15272d1205", 7, False),
    (0x062ACE05, "488b0d74281205", 7, False),
    (0x062ABAE6, "488b15133c1205", 7, True),
    (0x062AC767, "488b15922f1205", 7, True),
    (0x062AC489, "488b15e8311205", 8, False),
    (0x062AC93F, "488b0d322d1205", 8, False),
    (0x062ABA82, "488b156f3c1205", 8, True),
    (0x062AC237, "488b15ba341205", 8, True),
    (0x062ACE18, "488b1569281205", 9, False),
    (0x062AD2C9, "488b0db8231205", 9, False),
    (0x062ABB4A, "488b15b73b1205", 9, True),
    (0x062ACC37, "488b15ca2a1205", 9, True),
    (0x062AD2DC, "488b15ad231205", 10, False),
    (0x062AD732, "488b0d571f1205", 10, False),
    (0x062ABBAE, "488b155b3b1205", 10, True),
    (0x062AD0F6, "488b1513261205", 10, True),
    (0x062AD920, "488b15891d1205", 11, False),
    (0x062ADB36, "488b0d731b1205", 11, False),
    (0x062ABC76, "488b15b33a1205", 11, True),
    (0x062AD79A, "488b158f1f1205", 11, True),
    (0x062ABC12, "488b150f3b1205", 12, True),
    (0x062AC69F, "488b1582301205", 12, True),
    (0x062ACB6F, "488b15b22b1205", 12, True),
    (0x062AD02E, "488b15f3261205", 12, True),
    (0x062AD500, "488b1521221205", 12, True),
    (0x062AD7FE, "488b15231f1205", 12, True),
    (0x062ADA13, "488b150e1d1205", 12, True),
    (0x062ADD87, "488b159a191205", 12, True),
    (0x062ABCDA, "488b157f3a1205", 13, True),
    (0x062ADF17, "488b1542181205", 13, True),
    (0x062AA78C, "4c8b35554f1205", 14, False),
    (0x062AED24, "4c8b25bd091205", 14, False),
    (0x062ABD3E, "488b15233a1205", 14, True),
    (0x062ADF7B, "488b15e6171205", 14, True),
    (0x062AE69B, "4c8b254e101205", 15, False),
    (0x062ABDA2, "488b15c7391205", 15, True),
    (0x062ADFDF, "488b158a171205", 15, True),
)


def install_nested_display_grid_buffers(scene_code, scene_code_rva, export_iat_rva,
                                        app_retarget, read_bytes):
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "retire": export_iat_rva(_RETIRE),
        "check": export_iat_rva(_CHECK),
    }
    fragment, patches = bytearray(), []
    base = scene_code_rva + len(scene_code)

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected display grid instructions at ELF {site:#x}")

    def begin(site, original):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        return _Thunk(addr, _pe(site), original, iats)

    def slot_bool(site, original, index, explicit, symbol):
        thunk = begin(site, original)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        thunk.emit(b"\xba" + struct.pack("<I", explicit))
        if symbol == "check":
            thunk.emit(b"\xb9" + struct.pack("<I", site))
        thunk.image()
        thunk.call(symbol)
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    check(0x03868C7D, "e83e010000")
    check(0x0386561F, "e89c000000")
    check(0x0135E038, "cd41e933fbffff")
    for index, (root, view, drop_root, drop_view) in enumerate(_MEMBERS):
        for operation, (site, window) in enumerate((root, view)):
            check(site + 5, window[10:])
            thunk = begin(site, window[:10])
            thunk.emit(b"\xbe" + struct.pack("<I", operation))
            thunk.emit(b"\xba" + struct.pack("<I", index))
            thunk.emit("488b8c24000200004989e8")  # RCX = _SAVE spill, R8 = original RBP.
            thunk.image()
            thunk.call("prepare")
            thunk.emit("85c0")
            thunk.rel("0f84", "stock")
            if operation == 1:
                thunk.emit("83f804")
                thunk.rel("0f84", "stock")  # Stock null-root INT41.
            thunk.emit("83f801")
            thunk.rel("0f84", "sidecar")
            thunk.emit("83f803")
            thunk.rel("0f85", "reject")
            thunk.at("sidecar")
            thunk.emit("31c0")
            thunk.keep_result()
            thunk.restore()
            thunk.resume()
            thunk.at("stock")
            thunk.restore()
            thunk.replay(1, 5)
            fragment.extend(thunk.finish())

        slot_bool(*drop_view, index, True, "retire")
        slot_bool(*drop_root, index, False, "retire")

    for site, original, index, explicit in _READS:
        slot_bool(site, original, index, explicit, "check")

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
