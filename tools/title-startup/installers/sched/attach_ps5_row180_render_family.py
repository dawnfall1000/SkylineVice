"""Checked producer, retirement, and binding guards for the early 063EF5E0 family."""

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

_PREPARE = b"skylinevice_prepare_row180_render_family"
_RETIRE = b"skylinevice_retire_row180_render_family"
_GUARD = b"skylinevice_guard_row180_render_family"
EXPORTS = (_PREPARE, _RETIRE, _GUARD)

_FACTORIES = (
    (sym("Row180RenderFamilyFactoriesAnchor1"), "e85ea20dfb4883c4204c8d6d", 0),
    (sym("Row180RenderFamilyFactoriesAnchor2"), "e800a20dfb4883c4208b352a", 1),
    (sym("Row180RenderFamilyFactoriesAnchor3"), "e848c447fd4883c410488b15", 2),
    (sym("Row180RenderFamilyFactoriesAnchor4"), "e84ae3f6fa8b35c8b19d0548", 3),
    (sym("Row180RenderFamilyFactoriesAnchor5"), "e8e1c347fd4883c410488b15", 4),
    (sym("Row180RenderFamilyFactoriesAnchor6"), "e8ede2f6fa4c892b48890553", 5),
    (sym("Row180RenderFamilyFactoriesAnchor7"), "e8eaa00dfb4883c420c5f857", 6),
    (sym("Row180RenderFamilyFactoriesAnchor8"), "e893a00dfb4883c4208b35c9", 7),
    (sym("Row180RenderFamilyFactoriesAnchor9"), "e8dbc247fd4883c410488b15", 8),
    (sym("Row180RenderFamilyFactoriesAnchor10"), "e8e7e1f6fa8b3575b09d0548", 9),
    (sym("Row180RenderFamilyFactoriesAnchor11"), "e880c247fd4883c410488b15", 10),
    (sym("Row180RenderFamilyFactoriesAnchor12"), "e88be1f6fa488905140c9c05", 11),
)

_RETIREMENT = (
    (sym("Row180RenderFamilyRetirementAnchor13"), "488b3d3e6bc307", 0),
    (sym("Row180RenderFamilyRetirementAnchor14"), "488b3d266bc307", 1),
    (sym("Row180RenderFamilyRetirementAnchor15"), "488b3d659c9d05", 2),
    (sym("Row180RenderFamilyRetirementAnchor16"), "488b1dbb9c9d05", 3),
    (sym("Row180RenderFamilyRetirementAnchor17"), "488b3dfb9b9d05", 4),
    (sym("Row180RenderFamilyRetirementAnchor18"), "488b1d519c9d05", 5),
    (sym("Row180RenderFamilyRetirementAnchor19"), "488b3de6e3c307", 6),
    (sym("Row180RenderFamilyRetirementAnchor20"), "488b3ddee3c307", 7),
    (sym("Row180RenderFamilyRetirementAnchor21"), "488b3d07f79b05", 8),
    (sym("Row180RenderFamilyRetirementAnchor22"), "488b1d6df79b05", 9),
    (sym("Row180RenderFamilyRetirementAnchor23"), "488b3d91f79b05", 10),
    (sym("Row180RenderFamilyRetirementAnchor24"), "488b1df7f79b05", 11),
)

_READS = (
    (sym("Row180RenderFamilyReadsAnchor25"), "488b0d73ae480b", 0),
    (sym("Row180RenderFamilyReadsAnchor26"), "488b0dedac480b", 0),
    (sym("Row180RenderFamilyReadsAnchor27"), "488b053158b908", 5),
    (sym("Row180RenderFamilyReadsAnchor28"), "488b05e757b908", 2),
    (sym("Row180RenderFamilyReadsAnchor29"), "488b1500acb708", 0),
    (sym("Row180RenderFamilyReadsAnchor30"), "488b15c1aab708", 0),
    (sym("Row180RenderFamilyReadsAnchor31"), "488b153daab708", 0),
    (sym("Row180RenderFamilyReadsAnchor32"), "4e488b3580639d05", 2),
    (sym("Row180RenderFamilyReadsAnchor33"), "488b3570639d05", 5),
    (sym("Row180RenderFamilyReadsAnchor34"), "488b1523639d05", 3),
    (sym("Row180RenderFamilyReadsAnchor35"), "488b35bbb39b05", 8),
    (sym("Row180RenderFamilyReadsAnchor36"), "488b35b2b39b05", 10),
    (sym("Row180RenderFamilyReadsAnchor37"), "488b157db39b05", 9),
    (sym("Row180RenderFamilyReadsAnchor38"), "488b051cb39b05", 8),
    (sym("Row180RenderFamilyReadsAnchor39"), "488b15d7b29b05", 11),
    (sym("Row180RenderFamilyReadsAnchor40"), "488b358a9e9b05", 10),
    (sym("Row180RenderFamilyReadsAnchor41"), "488b3d859d9b05", 10),
    (sym("Row180RenderFamilyReadsAnchor42"), "488b05239c9b05", 10),
    (sym("Row180RenderFamilyReadsAnchor43"), "488b3def859b05", 10),
    (sym("Row180RenderFamilyReadsAnchor44"), "40488b3da45b9b05", 10),
    (sym("Row180RenderFamilyReadsAnchor45"), "4c8b3dcdf59c05", 2),
    (sym("Row180RenderFamilyReadsAnchor46"), "488b354df59c05", 4),
    (sym("Row180RenderFamilyReadsAnchor47"), "488b1d75f39c05", 2),
    (sym("Row180RenderFamilyReadsAnchor48"), "488b3df4f29c05", 4),
    (sym("Row180RenderFamilyReadsAnchor49"), "488b05d7449b05", 10),
    (sym("Row180RenderFamilyReadsAnchor50"), "488b3d733b9b05", 10),
    (sym("Row180RenderFamilyReadsAnchor51"), "488b056a8f9c05", 2),
    (sym("Row180RenderFamilyReadsAnchor52"), "488b0d7f879c05", 2),
    (sym("Row180RenderFamilyReadsAnchor53"), "488b0d64809c05", 4),
    (sym("Row180RenderFamilyReadsAnchor54"), "488b3d6ad09a05", 10),
    (sym("Row180RenderFamilyReadsAnchor55"), "488b3566cf9a05", 8),
    (sym("Row180RenderFamilyReadsAnchor56"), "488b156fcf9a05", 10),
    (sym("Row180RenderFamilyReadsAnchor57"), "4c8b355e6f9c05", 2),
    (sym("Row180RenderFamilyReadsAnchor58"), "4c8b15dd6e9c05", 4),
    (sym("Row180RenderFamilyReadsAnchor59"), "488b0554c09a05", 10),
    (sym("Row180RenderFamilyReadsAnchor60"), "488b35ee509c05", 2),
    (sym("Row180RenderFamilyReadsAnchor61"), "488b35ba509c05", 4),
    (sym("Row180RenderFamilyReadsAnchor62"), "488b356eac9a05", 0),
    (sym("Row180RenderFamilyReadsAnchor63"), "488b352cac9a05", 8),
    (sym("Row180RenderFamilyReadsAnchor64"), "488b35f8ab9a05", 10),
    (sym("Row180RenderFamilyReadsAnchor65"), "488b3528919a05", 10),
    (sym("Row180RenderFamilyReadsAnchor66"), "488b3d45909a05", 10),
    (sym("Row180RenderFamilyReadsAnchor67"), "488b3d0b649a05", 10),
    (sym("Row180RenderFamilyReadsAnchor68"), "4c8b052b019c05", 2),
    (sym("Row180RenderFamilyReadsAnchor69"), "488b3d8a009c05", 4),
    (sym("Row180RenderFamilyReadsAnchor70"), "488b05abff9b05", 2),
    (sym("Row180RenderFamilyReadsAnchor71"), "488b3532ff9b05", 4),
    (sym("Row180RenderFamilyReadsAnchor72"), "488b3de3359a05", 10),
    (sym("Row180RenderFamilyReadsAnchor73"), "488b0d4fd19b05", 2),
    (sym("Row180RenderFamilyReadsAnchor74"), "4c8b0598d09b05", 4),
    (sym("Row180RenderFamilyReadsAnchor75"), "4c8b1d78cf9b05", 2),
    (sym("Row180RenderFamilyReadsAnchor76"), "488b35e3ce9b05", 4),
    (sym("Row180RenderFamilyReadsAnchor77"), "488b357e179a05", 10),
    (sym("Row180RenderFamilyReadsAnchor78"), "488b35bb169a05", 10),
    (sym("Row180RenderFamilyReadsAnchor79"), "488b3d010e9a05", 10),
    (sym("Row180RenderFamilyReadsAnchor80"), "488b3dbda99b05", 2),
    (sym("Row180RenderFamilyReadsAnchor81"), "488b1531a99b05", 4),
    (sym("Row180RenderFamilyReadsAnchor82"), "4c8b2d58a89b05", 2),
    (sym("Row180RenderFamilyReadsAnchor83"), "4c8b05dca79b05", 4),
    (sym("Row180RenderFamilyReadsAnchor84"), "488b3532f79905", 10),
    (sym("Row180RenderFamilyReadsAnchor85"), "4c8b1d10919b05", 2),
    (sym("Row180RenderFamilyReadsAnchor86"), "488b1d81909b05", 4),
    (sym("Row180RenderFamilyReadsAnchor87"), "488b35e0d59905", 10),
    (sym("Row180RenderFamilyReadsAnchor88"), "4c8b1d7e749b05", 2),
    (sym("Row180RenderFamilyReadsAnchor89"), "488b3d01749b05", 4),
    (sym("Row180RenderFamilyReadsAnchor90"), "488b0d6bc29905", 1),
    (sym("Row180RenderFamilyReadsAnchor91"), "488b057a399a05", 6),
    (sym("Row180RenderFamilyReadsAnchor92"), "488b0544399a05", 7),
)


_VIEWS = (3, 5, 9, 11)


def install_row180_render_family(
    scene_code, scene_code_rva, export_iat_rva, app_retarget, read_bytes, *, bound_reads=()
):
    """An admitted native binding fragment may claim its exact original load sites."""
    iats = {
        "prepare": export_iat_rva(_PREPARE),
        "retire": export_iat_rva(_RETIRE),
        "guard": export_iat_rva(_GUARD),
    }
    bound_reads = frozenset(bound_reads)
    if not bound_reads <= {site for site, _, _ in _READS}:
        raise ValueError("Unknown 063EF5E0 binding replacement")
    base = scene_code_rva + len(scene_code)
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected renderer-family bytes at ELF {site:#x}")

    def begin(site, original, index):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        thunk = _Thunk(addr, _pe(site), original, iats)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        return thunk

    check(sym("Row180PhG1AnchorsAnchor79"), "e8679af1ff")
    check(sym("Row180RenderFamilyRow180RenderFamilyAnchor94"), "554889e541574156")
    check(sym("Row180RenderFamilyRow180RenderFamilyAnchor95"), "e967e9ffff")
    check(sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41")
    for site, window, index in _FACTORIES:
        check(site + 5, window[10:])
        thunk = begin(site, window[:10], index)
        thunk.emit("488b9424000200004889e9")  # Saved arguments and original RBP.
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        if index in _VIEWS:
            thunk.emit("83f804")
            thunk.rel("0f84", "stock")  # Real null-root diagnostic.
        thunk.emit("83f805")
        thunk.rel("0f84", "view_failed")
        thunk.emit("83f801")
        thunk.rel("0f84", "sidecar")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.at("sidecar")
        thunk.emit("31c0")  # The title slot stays vacant for a native resource.
        thunk.keep_result()
        thunk.restore()
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        thunk.replay(1, 5)
        thunk.at("view_failed")
        thunk.restore()
        thunk.emit("cd410f0b")
        fragment.extend(thunk.finish())

    for entries, key in ((_RETIREMENT, "retire"), (_READS, "guard")):
        for site, original, index in entries:
            if key == "guard" and site in bound_reads:
                check(site, original)
                continue
            thunk = begin(site, original, index)
            if key == "guard":
                thunk.emit(b"\xba" + struct.pack("<I", site))
            thunk.image()
            thunk.call(key)
            thunk.emit("84c0")
            thunk.rel("0f84", "reject")
            thunk.restore()
            size = len(bytes.fromhex(original))
            thunk.replay(size - 4, size)
            fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
