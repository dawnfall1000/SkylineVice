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


from installers.symbols import sym
import struct

from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_nested_display_grid_buffer"
_RETIRE = b"skylinevice_retire_nested_display_grid_buffer"
_CHECK = b"skylinevice_check_nested_display_grid_read"
EXPORTS = (_PREPARE, _RETIRE, _CHECK)

# Root call and store, view call and store, then root and view cleanup loads.
_MEMBERS = (
    ((sym("CreateRetailFirstStructuredDisplayGridRoot"), "e8230900004883c42048890500a7df08"), (sym("NestedDisplayGridBuffersMembersAnchor63"), "e83789d8fe48890528a5df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor64"), "488b3d659db607"), (sym("NestedDisplayGridBuffersMembersAnchor65"), "488b3d959fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor66"), "e8ed0800004883c420488905d2a6df08"), (sym("NestedDisplayGridBuffersMembersAnchor67"), "e81389d8fe4889050ca5df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor68"), "488b3d529db607"), (sym("NestedDisplayGridBuffersMembersAnchor69"), "488b3d829fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor70"), "e8b80800004883c42048890575a6df08"), (sym("NestedDisplayGridBuffersMembersAnchor71"), "e8ef88d8fe488905c0a4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor72"), "488b3db19db607"), (sym("NestedDisplayGridBuffersMembersAnchor73"), "488b3de19fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor74"), "e8830800004883c42048890548a6df08"), (sym("NestedDisplayGridBuffersMembersAnchor75"), "e8cb88d8fe488905a4a4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor76"), "488b3d9e9db607"), (sym("NestedDisplayGridBuffersMembersAnchor77"), "488b3dce9fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor78"), "e84e0800004883c4204889053ba6df08"), (sym("NestedDisplayGridBuffersMembersAnchor79"), "e88388d8fe48890584a4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor80"), "488b3d3f9db607"), (sym("NestedDisplayGridBuffersMembersAnchor81"), "488b3d6f9fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor82"), "e8190800004883c4204889050ea6df08"), (sym("NestedDisplayGridBuffersMembersAnchor83"), "e85f88d8fe48890568a4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor84"), "488b3d2c9db607"), (sym("NestedDisplayGridBuffersMembersAnchor85"), "488b3d5c9fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor86"), "e8e40700004883c420488905e1a5df08"), (sym("NestedDisplayGridBuffersMembersAnchor87"), "e83b88d8fe4889054ca4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor88"), "488b3d199db607"), (sym("NestedDisplayGridBuffersMembersAnchor89"), "488b3d499fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor90"), "e81f0b00004883c420488905c4a8df08"), (sym("NestedDisplayGridBuffersMembersAnchor91"), "e8a389d8fe4889055ca5df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor92"), "488b3dea9db607"), (sym("NestedDisplayGridBuffersMembersAnchor93"), "488b3d1aa0b607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor94"), "e8e70a00004883c42048890584a8df08"), (sym("NestedDisplayGridBuffersMembersAnchor95"), "e87f89d8fe48890530a5df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor96"), "488b3dfd9db607"), (sym("NestedDisplayGridBuffersMembersAnchor97"), "488b3d2da0b607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor98"), "e8af0a00004883c4204889055ca8df08"), (sym("NestedDisplayGridBuffersMembersAnchor99"), "e8c789d8fe48890588a5df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor100"), "488b3dd79db607"), (sym("NestedDisplayGridBuffersMembersAnchor101"), "488b3d07a0b607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor102"), "e8770a00004883c4204889052ca8df08"), (sym("CreateRetailFixedDisplayGridBufferView"), "e8eb89d8fe488905b4a5df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor104"), "488b3dc49db607"), (sym("NestedDisplayGridBuffersMembersAnchor105"), "488b3df49fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor106"), "e83f0a00004883c42048890514a8df08"), (sym("NestedDisplayGridBuffersMembersAnchor107"), "e85b89d8fe48890544a5df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor108"), "488b3d789db607"), (sym("NestedDisplayGridBuffersMembersAnchor109"), "488b3da89fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor110"), "e8070a00004883c420488905d4a7df08"), (sym("NestedDisplayGridBuffersMembersAnchor111"), "e8a788d8fe48890588a4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor112"), "488b3d8b9db607"), (sym("NestedDisplayGridBuffersMembersAnchor113"), "488b3dbb9fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor114"), "e8cf0900004883c420488905d4a7df08"), (sym("NestedDisplayGridBuffersMembersAnchor115"), "e8ce87d8fe488905e7a3df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor116"), "488b3d069db607"), (sym("NestedDisplayGridBuffersMembersAnchor117"), "488b3d369fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor118"), "e8970900004883c420488905a4a7df08"), (sym("NestedDisplayGridBuffersMembersAnchor119"), "e81788d8fe48890538a4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor120"), "488b3df39cb607"), (sym("NestedDisplayGridBuffersMembersAnchor121"), "488b3d239fb607")),
    ((sym("NestedDisplayGridBuffersMembersAnchor122"), "e85f0900004883c42048890574a7df08"), (sym("NestedDisplayGridBuffersMembersAnchor123"), "e8f387d8fe4889051ca4df08"),
     (sym("NestedDisplayGridBuffersMembersAnchor124"), "488b3de09cb607"), (sym("NestedDisplayGridBuffersMembersAnchor125"), "488b3d109fb607")),
)

_READS = (
    (sym("NestedDisplayGridBuffersReadsAnchor1"), "488b15ba1c1205", 0, True),
    (sym("NestedDisplayGridBuffersReadsAnchor2"), "488b15d61a1205", 0, True),
    (sym("NestedDisplayGridBuffersReadsAnchor3"), "488b1525381205", 1, True),
    (sym("NestedDisplayGridBuffersReadsAnchor4"), "488b155e1c1205", 1, True),
    (sym("NestedDisplayGridBuffersReadsAnchor5"), "488b157a1a1205", 1, True),
    (sym("NestedDisplayGridBuffersReadsAnchor6"), "488b1576341205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor7"), "488b15d6301205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor8"), "488b15062c1205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor9"), "488b1547271205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor10"), "488b1575221205", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor11"), "488b15d2fd1105", 2, True),
    (sym("NestedDisplayGridBuffersReadsAnchor12"), "488b1516301205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor13"), "488b15462b1205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor14"), "488b1587261205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor15"), "488b15b5211205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor16"), "488b156a1d1205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor17"), "488b15f6191205", 3, True),
    (sym("NestedDisplayGridBuffersReadsAnchor18"), "488b1556191205", 4, True),
    (sym("NestedDisplayGridBuffersReadsAnchor19"), "488b15fa181205", 5, True),
    (sym("NestedDisplayGridBuffersReadsAnchor20"), "488b159e181205", 6, True),
    (sym("NestedDisplayGridBuffersReadsAnchor21"), "4c8b2517111205", 6, False),
    (sym("NestedDisplayGridBuffersReadsAnchor22"), "488b15272d1205", 7, False),
    (sym("NestedDisplayGridBuffersReadsAnchor23"), "488b0d74281205", 7, False),
    (sym("NestedDisplayGridBuffersReadsAnchor24"), "488b15133c1205", 7, True),
    (sym("NestedDisplayGridBuffersReadsAnchor25"), "488b15922f1205", 7, True),
    (sym("NestedDisplayGridBuffersReadsAnchor26"), "488b15e8311205", 8, False),
    (sym("NestedDisplayGridBuffersReadsAnchor27"), "488b0d322d1205", 8, False),
    (sym("NestedDisplayGridBuffersReadsAnchor28"), "488b156f3c1205", 8, True),
    (sym("NestedDisplayGridBuffersReadsAnchor29"), "488b15ba341205", 8, True),
    (sym("NestedDisplayGridBuffersReadsAnchor30"), "488b1569281205", 9, False),
    (sym("NestedDisplayGridBuffersReadsAnchor31"), "488b0db8231205", 9, False),
    (sym("NestedDisplayGridBuffersReadsAnchor32"), "488b15b73b1205", 9, True),
    (sym("NestedDisplayGridBuffersReadsAnchor33"), "488b15ca2a1205", 9, True),
    (sym("NestedDisplayGridBuffersReadsAnchor34"), "488b15ad231205", 10, False),
    (sym("NestedDisplayGridBuffersReadsAnchor35"), "488b0d571f1205", 10, False),
    (sym("NestedDisplayGridBuffersReadsAnchor36"), "488b155b3b1205", 10, True),
    (sym("NestedDisplayGridBuffersReadsAnchor37"), "488b1513261205", 10, True),
    (sym("NestedDisplayGridBuffersReadsAnchor38"), "488b15891d1205", 11, False),
    (sym("NestedDisplayGridBuffersReadsAnchor39"), "488b0d731b1205", 11, False),
    (sym("NestedDisplayGridBuffersReadsAnchor40"), "488b15b33a1205", 11, True),
    (sym("NestedDisplayGridBuffersReadsAnchor41"), "488b158f1f1205", 11, True),
    (sym("NestedDisplayGridBuffersReadsAnchor42"), "488b150f3b1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor43"), "488b1582301205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor44"), "488b15b22b1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor45"), "488b15f3261205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor46"), "488b1521221205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor47"), "488b15231f1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor48"), "488b150e1d1205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor49"), "488b159a191205", 12, True),
    (sym("NestedDisplayGridBuffersReadsAnchor50"), "488b157f3a1205", 13, True),
    (sym("NestedDisplayGridBuffersReadsAnchor51"), "488b1542181205", 13, True),
    (sym("NestedDisplayGridBuffersReadsAnchor52"), "4c8b35554f1205", 14, False),
    (sym("NestedDisplayGridBuffersReadsAnchor53"), "4c8b25bd091205", 14, False),
    (sym("NestedDisplayGridBuffersReadsAnchor54"), "488b15233a1205", 14, True),
    (sym("NestedDisplayGridBuffersReadsAnchor55"), "488b15e6171205", 14, True),
    (sym("NestedDisplayGridBuffersReadsAnchor56"), "4c8b254e101205", 15, False),
    (sym("NestedDisplayGridBuffersReadsAnchor57"), "488b15c7391205", 15, True),
    (sym("NestedDisplayGridBuffersReadsAnchor58"), "488b158a171205", 15, True),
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

    check(sym("NestedDisplayGridBuffersNestedDisplayGridBuffersAnchor59"), "e83e010000")
    check(sym("NestedDisplayGridBuffersNestedDisplayGridBuffersAnchor60"), "e89c000000")
    check(sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff")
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
