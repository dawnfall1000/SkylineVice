"""Checked row 180 subsurface half-resolution root/alias engine cut."""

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
from installers.vkcore.attach_ps5_row181_mirror import _Thunk as _StockCall
from installers.sched.attach_ps5_row188_189 import _Thunk, _pe

_SYMBOLS = {
    "root": b"skylinevice_prepare_row180_subsurface_half_root",
    "alias": b"skylinevice_prepare_row180_subsurface_half_alias",
    "owner": b"skylinevice_startup_row180_subsurface_half_target_native",
    "retire": b"skylinevice_retire_row180_subsurface_half_target",
}
EXPORTS = tuple(_SYMBOLS.values())

_ROOT = (sym("Row180SubsurfaceHalfTargetRootAnchor2"), "e8ddbdffff")
_ALIAS = (sym("Row180SubsurfaceHalfTargetAliasAnchor3"), "e832ae35fe")
_ROOT_SLOT = sym("Row180SubsurfaceHalfTargetRootSlot")
_RETIRE = (sym("Row180SubsurfaceHalfTargetRetireAnchor4"), "4c8b35fd22a405")

# All direct RIP-relative consumer reads of the two publications, including
# alternate and reload paths. None is redirected to a fake guest descriptor.
_READS = (
    (sym("Row180SubsurfaceHalfTargetReadsAnchor5"), "4c8b35a0038808"),
    (sym("Row180SubsurfaceHalfTargetReadsAnchor6"), "4c8b3578038808"),
    (sym("Row180SubsurfaceHalfTargetReadsAnchor7"), "488b050029a705"),
    (sym("Row180SubsurfaceHalfTargetReadsAnchor8"), "488b05bd28a705"),
    (sym("Row180SubsurfaceHalfTargetReadsAnchor9"), "488b051ee08708"),
    (sym("Row180SubsurfaceHalfTargetReadsAnchor10"), "488b05dadf8708"),
)

_ANCHORS = (
    # Stop before the nested bank call; a sibling owns that bank.
    (sym("Row180SubsurfaceHalfTargetAnchorsAnchor11"), "837f74020f9c05e6166b08e8f0e9ffff4889df4189c6e835e9ffff"
     "4489f34189c4448b05a0f76f08448b0d9df76f08488d3d8a156b08be51005500"
     "d1fb41d1fc803daa166b0800440f45f3410f45c44183f8014183d0004183f9014489f289c14183d100"),
    (sym("Row180SubsurfaceHalfTargetAnchorsAnchor12"), "488b35f0156b08488d55b2488d4dc0c5f857c066891a6644896202"
     "66c742040100c6420a01c74206013eff0066c7420b0000c6420d00c5f81101"
     "4883ec08bf4600550041b8010000004531c96a006a0068a8000000"),
    (sym("Row180SubsurfaceHalfTargetAnchorsAnchor13"), "4883c4204889c34885c07416488b3592156b084889df"),
    (sym("Row180SubsurfaceHalfTargetAnchorsAnchor14"), "48890583156b0848891d74156b08498b07483b45d8750d4883c4305b415c415e415f5dc3"),
    # Full-range storage alias recipe for format 0x3e, with prior view in RDX.
    (sym("Row180SubsurfaceHalfTargetAnchorsAnchor15"), "c5f81145d0c745e0ff0f000048c745e4000000000fb647134883f8377710"
     "48b90000100000018000480fa3c1722983f8767424488b7f08488d75d0e81e000000"),
    (sym("PrimaryCompanionViewRequestSeed"), "02000000000000000f00000000000000"),
    (sym("Row180SubsurfaceHalfTargetAnchorsAnchor17"), "4c8b3dfe22a4054d85ff7447498b47084885c07429f64010047523488b4030"
     "4885c0741a488b0889ca83e20783fa020f847c8a00004883e1f84889c875e64c89ff"
     "e817df6efbbe200000004c89ffe8fa70ecf94d85f674084c89f7e89d114ffd"
     "488b3df620f10431c04889059522a4054889058622a405"),
)


def install_row180_subsurface_half_target(scene_code, scene_code_rva, export_iat_rva,
                                          app_retarget, read_bytes):
    """Append the checked root, alias, retirement and legacy consumer detours.

    Root(image, prior, desc, clear) returns 0 (stock), 1 (transient root token),
    or 3 (null root, skips alias). Alias(image, root, prior) returns 0 (stock),
    1 (native) or 3 (native null); both native results clear the root token
    before replaying the original alias and root stores. Other statuses trap.
    """
    base = scene_code_rva + len(scene_code)
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 subsurface half-target bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def stock(thunk, site):
        thunk.at("stock")
        thunk.restore()
        original = _StockCall(thunk.base + len(thunk.code))
        original.stock_call(site, thunk.original)
        thunk.emit(original.code)

    for site, original in _ANCHORS:
        check(site, original)

    thunk = begin(*_ROOT)
    # Check the only supported producer recipe's live-ins. _SAVE's spill
    # pointer is 0xd0 below pre-CALL RSP and at +0x200 from aligned RSP.
    thunk.emit("4c8b9c2400020000")
    for compare in (
        "81ff46005500",                 # cmp edi, 0x550046
        "4183f801",                     # cmp r8d, 1
        "4d85c9",                       # test r9, r9
        "4c8d55b24c39d2",               # rdx = rbp-0x4e
        "4c8d55c04c39d1",               # rcx = rbp-0x40
        "4981bbd0000000a8000000",       # [r11+0xd0] = 0xa8
        "4983bbd800000000",             # [r11+0xd8] = 0
        "4983bbe000000000",             # [r11+0xe0] = 0
    ):
        thunk.emit(compare)
        thunk.rel("0f85", "reject")
    thunk.image()
    thunk.call("root")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f84", "native")
    thunk.emit("83f803")
    thunk.rel("0f85", "reject")
    thunk.restore()
    thunk.emit("b800000000")
    thunk.resume()
    thunk.at("native")
    thunk.restore()
    # Token cannot be a stock heap shell; the original RAX->RBX->RDI
    # continuation passes it directly to the second checked call.
    thunk.rel("488d05", _pe(_ROOT_SLOT))
    thunk.resume()
    stock(thunk, _ROOT[0])
    fragment.extend(thunk.finish())

    thunk = begin(*_ALIAS)
    thunk.emit("4839df")  # cmp rdi, rbx (root live-in)
    thunk.rel("0f85", "reject")
    thunk.emit("4889f24889fe")  # prior -> rdx, root -> rsi
    thunk.image()
    thunk.call("alias")
    thunk.emit("85c0")
    thunk.rel("0f84", "stock")
    thunk.emit("83f801")
    thunk.rel("0f84", "native")
    thunk.emit("83f803")
    thunk.rel("0f85", "reject")
    thunk.at("native")
    thunk.restore()
    thunk.emit("b800000000bb00000000")  # scrub token from original RAX/RBX stores
    thunk.resume()
    stock(thunk, _ALIAS[0])
    fragment.extend(thunk.finish())

    thunk = begin(*_RETIRE)
    thunk.image()
    thunk.call("retire")
    thunk.emit("83f801")
    thunk.rel("0f87", "reject")
    thunk.restore()
    thunk.replay(3, 7)
    fragment.extend(thunk.finish())

    for site, original in _READS:
        thunk = begin(site, original)
        thunk.test_mask("owner", 1)
        thunk.rel("0f85", "reject")
        thunk.restore()
        thunk.replay(3, 7)
        fragment.extend(thunk.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
