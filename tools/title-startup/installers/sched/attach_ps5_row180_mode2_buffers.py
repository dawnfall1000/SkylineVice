"""Install the checked mode-two buffer group in row 180."""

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
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_PREPARE = b"skylinevice_prepare_row180_mode2_buffer"

_RETIRE = b"skylinevice_retire_row180_mode2_buffer"
_CHECK = b"skylinevice_check_row180_mode2_buffer_read"
EXPORTS = (_PREPARE, _RETIRE, _CHECK)

_FACTORIES = (
    (sym("AllocateRetailFirstRow180ModeTwoBuffer"), "e81b980a004883c420488b15c8ea4709488d5d9048b900000000ffffffff4889c748890530321d0b", 0),
    (sym("Row180Mode2BuffersFactoriesAnchor2"), "e8591ae3fe4889059aea4709", 1),
    (sym("Row180Mode2BuffersFactoriesAnchor3"), "e86fd8f9fe4883c420488905bc311d0b", 2),
    (sym("Row180Mode2BuffersFactoriesAnchor4"), "e82bd8f9fe4883c420488905b0e94709", 3),
    (sym("Row180Mode2BuffersFactoriesAnchor5"), "e8f1d7f9fe4883c4204889057ee94709", 4),
    (sym("Row180Mode2BuffersFactoriesAnchor6"), "e8bdd7f9fe4883c42048890532311d0b", 5),
    (sym("Row180Mode2BuffersFactoriesAnchor7"), "e8c9960a004883c420488b15aeec47094c8d759049bf00000000ffffffff4889c74889058eec4709", 6),
    (sym("Row180Mode2BuffersFactoriesAnchor8"), "e80719e3fe48890580ec4709", 7),
    (sym("Row180Mode2BuffersFactoriesAnchor9"), "e827d7f9fe4883c42048890554ec4709", 8),
    (sym("Row180Mode2BuffersFactoriesAnchor10"), "e833960a004883c420488b1520e947094889c74c89f64d893e488905f81ca409", 9),
    (sym("Row180Mode2BuffersFactoriesAnchor11"), "e87f18e3fe488d8d68ffffffc5f857c0c4c17c114614c4c17c1106488905eae84709", 10),
    (sym("Row180Mode2BuffersFactoriesAnchor12"), "e8a5950a004883c420488b1532ea47094c8dbd5cffffff49be00000000ffffffff4889c74889050fea4709", 11),
    (sym("Row180Mode2BuffersFactoriesAnchor13"), "e8e017e3fe48890501ea4709", 12),
    (sym("Row180Mode2BuffersFactoriesAnchor14"), "e838950a004883c420488b15d5e947094889c74c89fe4d8937488905bde94709", 13),
    (sym("Row180Mode2BuffersFactoriesAnchor15"), "e88417e3fe488905b5e94709", 14),
    (sym("Row180Mode2BuffersFactoriesAnchor16"), "e8da940a004883c420488b154fe94709488db55cffffff4889c74d89374889052be94709", 15),
    (sym("Row180Mode2BuffersFactoriesAnchor17"), "e82217e3fe4889052be94709", 16),
    (sym("Row180Mode2BuffersFactoriesAnchor18"), "e87e940a004883c420488b15d3e84709488d4d904889c7488905b5e84709", 17),
    (sym("Row180Mode2BuffersFactoriesAnchor19"), "e8c216e3fe488905abe84709", 18),
)

_RETIREMENT = (
    (sym("Row180Mode2BuffersRetirementAnchor20"), "488b3d09ca3207", 0),
    (sym("Row180Mode2BuffersRetirementAnchor21"), "488b1de7825d05", 1),
    (sym("Row180Mode2BuffersRetirementAnchor22"), "488b3dcdc93207", 2),
    (sym("Row180Mode2BuffersRetirementAnchor23"), "488b3de9815d05", 3),
    (sym("Row180Mode2BuffersRetirementAnchor24"), "488b3dd5815d05", 4),
    (sym("Row180Mode2BuffersRetirementAnchor25"), "488b3da1c93207", 5),
    (sym("Row180Mode2BuffersRetirementAnchor26"), "488b3dcf845d05", 6),
    (sym("Row180Mode2BuffersRetirementAnchor27"), "488b1d35855d05", 7),
    (sym("Row180Mode2BuffersRetirementAnchor28"), "488b3dc3845d05", 8),
    (sym("Row180Mode2BuffersRetirementAnchor29"), "488b3d31b5b905", 9),
    (sym("Row180Mode2BuffersRetirementAnchor30"), "488b1da7815d05", 10),
    (sym("Row180Mode2BuffersRetirementAnchor31"), "488b3d67825d05", 11),
    (sym("Row180Mode2BuffersRetirementAnchor32"), "488b1dcd825d05", 12),
    (sym("Row180Mode2BuffersRetirementAnchor33"), "488b3d4b9b5d05", 13),
    (sym("Row180Mode2BuffersRetirementAnchor34"), "488b1db19b5d05", 14),
    (sym("Row180Mode2BuffersRetirementAnchor35"), "488b3d42985d05", 15),
    (sym("Row180Mode2BuffersRetirementAnchor36"), "488b1dc0985d05", 16),
    (sym("Row180Mode2BuffersRetirementAnchor37"), "488b3dba965d05", 17),
    (sym("Row180Mode2BuffersRetirementAnchor38"), "488b1d38975d05", 18),
)

_READS = (
    (sym("Row180Mode2BuffersReadsAnchor39"), "488b3584f54d0d", 0),
    (sym("Row180Mode2BuffersReadsAnchor40"), "488b058c5add0c", 0),
    (sym("Row180Mode2BuffersReadsAnchor41"), "488b0db740dd0c", 0),
    (sym("Row180Mode2BuffersReadsAnchor42"), "488b0d423add0c", 0),
    (sym("Row180Mode2BuffersReadsAnchor43"), "488b0d602fdd0c", 0),
    (sym("Row180Mode2BuffersReadsAnchor44"), "488b0598120b0c", 0),
    (sym("Row180Mode2BuffersReadsAnchor45"), "488b0d2565e70b", 0),
    (sym("Row180Mode2BuffersReadsAnchor46"), "488b056d543b0b", 0),
    (sym("Row180Mode2BuffersReadsAnchor47"), "488b3594554307", 0),
    (sym("Row180Mode2BuffersReadsAnchor48"), "488b0d1a0a2707", 0),
    (sym("Row180Mode2BuffersReadsAnchor49"), "488b0521f72607", 0),
    (sym("Row180Mode2BuffersReadsAnchor50"), "488b0d6ee32607", 0),
    (sym("Row180Mode2BuffersReadsAnchor51"), "488b0d39e12607", 0),
    (sym("Row180Mode2BuffersReadsAnchor52"), "488b0d2dd32607", 0),
    (sym("Row180Mode2BuffersReadsAnchor53"), "488b158405b708", 1),
    (sym("Row180Mode2BuffersReadsAnchor54"), "4c8b357604b708", 1),
    (sym("Row180Mode2BuffersReadsAnchor55"), "4c8b25f3216b05", 1),
    (sym("Row180Mode2BuffersReadsAnchor56"), "488b358efa4d0d", 2),
    (sym("Row180Mode2BuffersReadsAnchor57"), "488b054c5add0c", 2),
    (sym("Row180Mode2BuffersReadsAnchor58"), "488b054f0e0b0c", 2),
    (sym("Row180Mode2BuffersReadsAnchor59"), "488b052d543b0b", 2),
    (sym("Row180Mode2BuffersReadsAnchor60"), "488b35f8564307", 2),
    (sym("Row180Mode2BuffersReadsAnchor61"), "488b1548774007", 2),
    (sym("Row180Mode2BuffersReadsAnchor62"), "488b0581764007", 2),
    (sym("Row180Mode2BuffersReadsAnchor63"), "488b152b754007", 2),
    (sym("Row180Mode2BuffersReadsAnchor64"), "488b05e1f62607", 2),
    (sym("Row180Mode2BuffersReadsAnchor65"), "488b15332f6b05", 3),
    (sym("Row180Mode2BuffersReadsAnchor66"), "488b05452e6b05", 3),
    (sym("Row180Mode2BuffersReadsAnchor67"), "488b15262d6b05", 3),
    (sym("SourceLightProxyModeTwoUintRange"), "488b0d9ddc6a05", 3),
    (sym("Row180Mode2BuffersReadsAnchor69"), "488b15fe2e6b05", 4),
    (sym("Row180Mode2BuffersReadsAnchor70"), "488b05d92d6b05", 4),
    (sym("Row180Mode2BuffersReadsAnchor71"), "488b15f12c6b05", 4),
    (sym("Row180Mode2BuffersReadsAnchor72"), "488b0ddb1d6b05", 4),
    (sym("Row180Mode2BuffersReadsAnchor73"), "488b055df54d0d", 5),
    (sym("Row180Mode2BuffersReadsAnchor74"), "488b05c640dd0c", 5),
    (sym("Row180Mode2BuffersReadsAnchor75"), "488b05513add0c", 5),
    (sym("Row180Mode2BuffersReadsAnchor76"), "488b056f2fdd0c", 5),
    (sym("Row180Mode2BuffersReadsAnchor77"), "488b053465e70b", 5),
    (sym("Row180Mode2BuffersReadsAnchor78"), "488b1549c33207", 5),
    (sym("Row180Mode2BuffersReadsAnchor79"), "488b150dc33207", 5),
    (sym("Row180Mode2BuffersReadsAnchor80"), "488b15e2c13207", 5),
    (sym("Row180Mode2BuffersReadsAnchor81"), "488b15abc13207", 5),
    (sym("Row180Mode2BuffersReadsAnchor82"), "488b05290a2707", 5),
    (sym("Row180Mode2BuffersReadsAnchor83"), "488b057de32607", 5),
    (sym("Row180Mode2BuffersReadsAnchor84"), "488b0548e12607", 5),
    (sym("Row180Mode2BuffersReadsAnchor85"), "488b053cd32607", 5),
    (sym("Row180Mode2BuffersReadsAnchor86"), "488b15567e5d05", 8),
    (sym("Row180Mode2BuffersReadsAnchor87"), "4c8b351a7e5d05", 8),
    (sym("Row180Mode2BuffersReadsAnchor88"), "488b15117d5d05", 8),
    (sym("Row180Mode2BuffersReadsAnchor89"), "488b15da7c5d05", 8),
    (sym("Row180Mode2BuffersReadsAnchor90"), "488b154e698c08", 9),
    (sym("Row180Mode2BuffersReadsAnchor91"), "488b15269d8b08", 9),
    (sym("Row180Mode2BuffersReadsAnchor92"), "488b153f7a8b08", 9),
    (sym("Row180Mode2BuffersReadsAnchor93"), "488b153395b905", 9),
    (sym("Row180Mode2BuffersReadsAnchor94"), "488b350d94b905", 9),
    (sym("Row180Mode2BuffersReadsAnchor95"), "488b358c92b905", 9),
    (sym("Row180Mode2BuffersReadsAnchor96"), "488b35ad91b905", 9),
    (sym("Row180Mode2BuffersReadsAnchor97"), "488b352590b905", 9),
    (sym("Row180Mode2BuffersReadsAnchor98"), "488b35948eb905", 9),
    (sym("Row180Mode2BuffersReadsAnchor99"), "488b350b8db905", 9),
    (sym("Row180Mode2BuffersReadsAnchor100"), "488b35738bb905", 9),
    (sym("Row180Mode2BuffersReadsAnchor101"), "488b35ea89b905", 9),
    (sym("Row180Mode2BuffersReadsAnchor102"), "488b354605ac05", 9),
    (sym("Row180Mode2BuffersReadsAnchor103"), "488b35ce04ac05", 9),
    (sym("Row180Mode2BuffersReadsAnchor104"), "488b355b04ac05", 9),
    (sym("Row180Mode2BuffersReadsAnchor105"), "488b35e903ac05", 9),
    (sym("Row180Mode2BuffersReadsAnchor106"), "488b0517443008", 10),
    (sym("Row180Mode2BuffersReadsAnchor107"), "488b05d0433008", 10),
    (sym("Row180Mode2BuffersReadsAnchor108"), "2e488b0dde323008", 10),
    (sym("Row180Mode2BuffersReadsAnchor109"), "488b0560f9080b", 12),
    (sym("Row180Mode2BuffersReadsAnchor110"), "2e488b0d35f5080b", 12),
    (sym("Row180Mode2BuffersReadsAnchor111"), "488b0595a4a108", 12),
    (sym("Row180Mode2BuffersReadsAnchor112"), "488b054da4a108", 12),
    (sym("Row180Mode2BuffersReadsAnchor113"), "488b056298a108", 12),
    (sym("Row180Mode2BuffersReadsAnchor114"), "488b051b98a108", 12),
    (sym("Row180Mode2BuffersReadsAnchor115"), "488b053b6f5d05", 12),
    (sym("Row180Mode2BuffersReadsAnchor116"), "488b05f46e5d05", 12),
    (sym("Row180Mode2BuffersReadsAnchor117"), "488b05406b5d05", 12),
    (sym("Row180Mode2BuffersReadsAnchor118"), "488b05f96a5d05", 12),
    (sym("Row180Mode2BuffersReadsAnchor119"), "488b05ae695d05", 12),
    (sym("Row180Mode2BuffersReadsAnchor120"), "488b0567695d05", 12),
)

# Only the first member of these indexed stock arrays is owned here.
# The final two fields describe relocation of an instruction in the replay.
_INDEXED = (
    (sym("Row180Mode2BuffersIndexedAnchor121"), "488d355df9080b", 15, "4885c0", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor122"), "488d1533e4080b", 15, "4885c0", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor123"), "488d355723080b", 15, "4885c0", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor124"), "488d0d1c11b708", 15, "4885c0", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor125"), "488d0ded41a608", 15, "4885c0", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor126"), "488d0dc241a608", 17, "4885c0", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor127"), "488b0cc148894db0", 15, "4885c0", None, None),
    (sym("DeferredTiledBoundsAliasSite"), "488b0cca488b1558216b05", 18, "4885c9", 7, 11),
    (sym("Row180Mode2BuffersIndexedAnchor129"), "488d1574046b05", 16, "4885c9", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor130"), "488d3d5d046b05", 15, "4885c9", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor131"), "488d3536046b05", 17, "4885c9", 3, 7),
    (sym("Row180Mode2BuffersIndexedAnchor132"), "4c8b34c14c8b3cc6", 15, "4885c0", None, None),
)

# Indexed recreation of members 15/16 (B9AAD40/50) and 17/18 (B9AAD20/30).
# Only replace the calls. Keep the prior-slot loads, argument setup, stack
# adjustment, full-range view recipe stores and original result stores.
_RECREATION = (
    (sym("Row180Mode2BuffersRecreationAnchor133"), "e8a3653dfe", 15),
    (sym("Row180Mode2BuffersRecreationAnchor134"), "e8ece715fd", 16),
    (sym("Row180Mode2BuffersRecreationAnchor135"), "e85a613dfe", 17),
    (sym("Row180Mode2BuffersRecreationAnchor136"), "e8a3e315fd", 18),
)
_RECREATION_ROOT_ARGS = "bf80010000be08000000ba0100000031c941b8880000004531c943ff34ef41566a2d"
_RECREATION_VIEW_ARGS = "4889c7488d73604c896360448973684b8b14ef"
_RECREATION_ANCHORS = (
    (sym("Row180Mode2BuffersRecreationAnchorsSite137"), "4531ed8943084883ec084c8d3d3aba7a07" + _RECREATION_ROOT_ARGS),
    (sym("Row180Mode2BuffersRecreationAnchorsSite138"), "4883c4204b8904ef4c8d3d14ba7a07" + _RECREATION_VIEW_ARGS),
    (sym("Row180Mode2BuffersRecreationAnchorsAnchor139"), "4b8904ef"),
    (sym("Row180Mode2BuffersRecreationAnchorsSite140"), "4883ec084c8d3dd1b57a07" + _RECREATION_ROOT_ARGS),
    (sym("Row180Mode2BuffersRecreationAnchorsSite141"), "4883c4204b8904ef4c8d3dabb57a07" + _RECREATION_VIEW_ARGS),
    (sym("Row180Mode2BuffersRecreationAnchorsAnchor142"), "837b0c004b8904ef0f84ed000000"),
    (sym("PrimRawviewAnchorsAnchor7"), "4885ff0f84c6040000"),  # Null root branches to stock INT41.
)

# At these dereferences RCX holds the slot actually chosen by the stock cmov.
_SELECTED = (
    (sym("Row180Mode2BuffersSelectedAnchor144"), "4c8b21488b98d8ffffff"),
    (sym("Row180Mode2BuffersSelectedAnchor145"), "4c8b21b901000000"),
    (sym("Row180Mode2BuffersSelectedAnchor146"), "4c8b39488b98d8ffffff"),
)
_VIEWS = (1, 7, 10, 12, 14, 16, 18)


def install_row180_mode2_buffers(scene_code, scene_code_rva, export_iat_rva,
                                  app_retarget, read_bytes, *, exclude=()):
    """`exclude`: ELF sites already owned by a native consumer installer
    (attach_ps5_deferred_tiled_bounds.SITES owns the 062F89AD publication)."""
    base = scene_code_rva + len(scene_code)
    iats = {
        "prepare": export_iat_rva(_PREPARE),

        "retire": export_iat_rva(_RETIRE),
        "check": export_iat_rva(_CHECK),
    }
    fragment, patches = bytearray(), []

    def check(site, original):
        blob = bytes.fromhex(original)
        if read_bytes(_pe(site), len(blob)) != blob:
            raise ValueError(f"Unexpected row 180 mode-two buffer bytes at ELF {site:#x}")

    def begin(site, original, index):
        check(site, original)
        addr = base + len(fragment)
        patches.append((_pe(site), original, addr, b"\xe9"))
        thunk = _Thunk(addr, _pe(site), original, iats)
        thunk.emit(b"\xbe" + struct.pack("<I", index))
        return thunk

    check(sym("Row180Mode2BuffersRow180Mode2BuffersAnchor147"), "e8578005fc")
    check(sym("Row180Mode2BuffersRow180Mode2BuffersAnchor148"), "554889e541574156")
    check(sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41e933fbffff")
    for site, original in _RECREATION_ANCHORS:
        check(site, original)
    for site, window, index in _FACTORIES:
        check(site + 5, window[10:])
        thunk = begin(site, window[:10], index)
        thunk.emit("488b9424000200004889e9")  # RDX = saved args, RCX = original RBP.
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")
        if index in _VIEWS:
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

    for site, original, index in _RECREATION:
        thunk = begin(site, original, index)
        thunk.emit("4d85ed")  # Only the index-zero cells can have native owners.
        thunk.rel("0f85", "stock")
        # Same SysV spill layout as prepare: root stack args start at saved
        # +0xd0, and a view's live full-range recipe pointer is at saved +0x28.
        thunk.emit("488b9424000200004889e9")  # RDX = saved args, RCX = original RBP.
        thunk.emit(b"\x48\xbe" + struct.pack("<Q", (site << 32) | index))
        thunk.image()
        thunk.call("prepare")
        thunk.emit("85c0")
        thunk.rel("0f84", "stock")  # Unowned: replay with original arguments.
        if index in _VIEWS:
            thunk.emit("83f804")
            thunk.rel("0f84", "stock")  # Null root: let the stock factory diagnose it.
        thunk.emit("83f801")
        thunk.rel("0f84", "sidecar")
        thunk.emit("83f803")
        thunk.rel("0f85", "reject")
        thunk.at("sidecar")
        thunk.restore()
        thunk.emit("b800000000")  # RAX = null for the untouched stock publication.
        thunk.resume()
        thunk.at("stock")
        thunk.restore()
        # A relocated CALL would expose a different return address. Enter
        # stock with its original return word, live registers and stack args.
        stock = _StockCall(thunk.base + len(thunk.code))
        stock.stock_call(site, thunk.original)
        thunk.emit(stock.code)
        fragment.extend(thunk.finish())

    for cuts, symbol in ((_RETIREMENT, "retire"), (_READS, "check")):
        for site, original, index in cuts:
            thunk = begin(site, original, index)
            if symbol == "check":
                thunk.emit(b"\xba" + struct.pack("<I", site))
            thunk.image()
            thunk.call(symbol)
            thunk.emit("84c0")
            thunk.rel("0f84", "reject")
            thunk.restore()
            thunk.replay(len(bytes.fromhex(original)) - 4, len(bytes.fromhex(original)))
            fragment.extend(thunk.finish())

    for site, original, index, predicate, disp_offset, rip_end in _INDEXED:
        if site in exclude:
            continue
        thunk = begin(site, original, index)
        thunk.emit(predicate)
        thunk.rel("0f85", "stock")
        thunk.emit(b"\xba" + struct.pack("<I", site))
        thunk.image()
        thunk.call("check")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.at("stock")
        thunk.restore()
        thunk.replay(disp_offset, rip_end)
        fragment.extend(thunk.finish())

    for site, original in _SELECTED:
        thunk = begin(site, original, 12)
        thunk.rel("4c8d1d", _pe(sym("Row180Mode2BuffersRow180Mode2BuffersGlobal150")))
        thunk.emit("4c39d9")  # CMP RCX, R11.
        thunk.rel("0f84", "check")
        thunk.rel("4c8d1d", _pe(sym("Row180Mode2BuffersRow180Mode2BuffersGlobal151")))
        thunk.emit("4c39d9")
        thunk.rel("0f85", "stock")
        thunk.emit("be0e000000")  # ESI = member index 14.
        thunk.at("check")
        thunk.emit(b"\xba" + struct.pack("<I", site))
        thunk.image()
        thunk.call("check")
        thunk.emit("84c0")
        thunk.rel("0f84", "reject")
        thunk.at("stock")
        thunk.restore()
        thunk.replay()
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
