"""Checked row 180 compute graph declaration, backing/view pairs and guard."""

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
    "declare": b"skylinevice_prepare_startup_compute_graph_ops",
    "native": b"skylinevice_row180_hair_graph_native",
    "resource": b"skylinevice_prepare_row180_compute_graph_resource",
    "retire": b"skylinevice_retire_row180_compute_graph",
}
EXPORTS = tuple(_SYMBOLS.values())

_DECLARE = (sym("Row180ComputeGraphDeclareAnchor1"), "e8a78d0d00")
_GUARD = (sym("Row180ComputeGraphGuardAnchor2"), "554889e54157")
_RETIRE = (sym("Row180ComputeGraphRetireAnchor3"), "4c893d59a90008")
_ROOTS = (
    (sym("Row180ComputeGraphRootsAnchor4"), "e8ada6ffff", sym("Row180ComputeGraphRootsSite5")),
    (sym("Row180ComputeGraphRootsAnchor6"), "e86ea6ffff", 0x80000),
)
_VIEWS = (
    (sym("Row180ComputeGraphViewsAnchor7"), "e8b7ebffff", sym("Row180ComputeGraphViewsGlobal8")),
    (sym("Row180ComputeGraphViewsAnchor9"), "e878ebffff", sym("Row180ComputeGraphViewsGlobal10")),
)
_ANCHORS = (
    (sym("Row180ComputeGraphAnchorsAnchor11"), "e83fc439fd"),
    (sym("Row180ComputeGraphAnchorsAnchor12"), "488d3d59693e0631f6498b06488945e0"),
    (sym("Row180ComputeGraphAnchorsAnchor13"), "636f6d707574655f67726170685f6f707300"),
    (sym("Row180ComputeGraphAnchorsAnchor14"), "c5fd76c0488905649fc70a"),
    (sym("Row180ComputeGraphAnchorsAnchor15"), "bfa77534b7be0300000088159e90c70ac6059190c70aff"),
    (sym("Row180ComputeGraphAnchorsAnchor16"), "bf15002100be0000c000ba02000000b93900000041b88800000041b9ff000000"
                 "31db668905488cc70a48891c24"),
    (sym("Row180ComputeGraphAnchorsAnchor17"), "488d3d468cc70a4889c6488905348cc70a"),
    (sym("Row180ComputeGraphAnchorsAnchor18"), "bf15002100be00000800ba02000000b93900000041b88800000041b9ff00000048891c24"),
    (sym("Row180ComputeGraphAnchorsAnchor19"), "488d3d278cc70a4889c6488905158cc70a"),
    (sym("Row180ComputeGraphAnchorsAnchor20"), "488b174889f74c89fe4d892f41c7470800000000e8c3d9aefd"),
    (sym("Row180ComputeGraphAnchorsAnchor21"), "4d892f41c747080c000000488b5308e88dd9aefd"),
    (sym("Row180ComputeGraphAnchorsAnchor22"), "40000000"),  # alias override 0xc: 64 bits per texel
    (sym("Row180ComputeGraphAnchorsAnchor23"), "31c08705b08bc70abf2000000031c08705a78bc70a31c08705a78bc70a"
                 "31c087059b8bc70a48891d9c8bc70ae817a17ffc"),
    (sym("Row180ComputeGraphAnchorsAnchor24"), "488b3dd1a90008e8945f7bfa48c705c1a9000800000000"),
    (sym("Row180ComputeGraphAnchorsAnchor25"), "4531ffc5f9efc044893dd3a90008c5fa7f05bba90008488b3daca90008"
                 "e84f5f7bfa4c893da0a90008"),
    (sym("Row180ComputeGraphAnchorsAnchor26"), "31c0870539a90008"),
    (sym("Row180ComputeGraphAnchorsAnchor27"), "4885ff0f845e010000"),  # stock root release accepts null
)


def install_row180_compute_graph(scene_code, scene_code_rva, export_iat_rva,
                                 app_retarget, read_bytes):
    base = scene_code_rva + len(scene_code)
    iats = {key: export_iat_rva(symbol) for key, symbol in _SYMBOLS.items()}
    fragment, patches = bytearray(), []

    def check(site, original):
        expected = bytes.fromhex(original)
        if read_bytes(_pe(site), len(expected)) != expected:
            raise ValueError(f"Unexpected row 180 compute graph bytes at ELF {site:#010x}")

    def begin(site, original):
        check(site, original)
        address = base + len(fragment)
        patches.append((_pe(site), original, address, b"\xe9"))
        return _Thunk(address, _pe(site), original, iats)

    def stock_call(t, site):
        t.at("stock")
        t.restore()
        original = _StockCall(t.base + len(t.code))
        original.stock_call(site, t.original)
        t.emit(original.code)

    def require(t, comparisons):
        for compare in comparisons:
            t.emit(compare)
            t.rel("0f85", "reject")

    def resource(t, op):
        t.image()
        t.emit(f"be{op:02x}000000")  # SysV RSI = operation; RDI = image.
        t.call("resource")
        t.emit("83f801")
        t.rel("0f85", "reject")  # Native was selected; no stock fallback now.
        t.restore()

    for site, original in _ANCHORS:
        check(site, original)

    t = begin(*_DECLARE)
    t.image()
    t.call("declare")
    t.emit("83f801")
    t.rel("0f82", "stock")
    t.rel("0f87", "reject")
    t.restore()
    t.rel("8a15", _pe(sym("Row180ComputeGraphRow180ComputeGraphGlobal29")))  # DL is live at the stock semantic tail.
    t.resume(sym("Row180ComputeGraphAnchorsAnchor15"))
    stock_call(t, _DECLARE[0])
    fragment.extend(t.finish())

    for index, (site, original, count) in enumerate(_ROOTS):
        t = begin(site, original)
        t.test_mask("native", 2)
        t.rel("0f84", "stock")
        require(t, ("81ff15002100", f"81fe{count.to_bytes(4, 'little').hex()}",
                    "83fa02", "83f939", "4181f888000000", "4181f9ff000000",
                    "4885db", "4c8b9c24000200004983bbd000000000"))
        resource(t, index)
        t.emit("b800000000")  # Preserve the original RAX-to-guest-cell null store.
        t.resume()
        stock_call(t, site)
        fragment.extend(t.finish())

    for index, (site, original, cell) in enumerate(_VIEWS):
        t = begin(site, original)
        t.test_mask("native", 2)
        t.rel("0f84", "stock")
        t.rel("4c8d1d", _pe(cell))
        require(t, ("4c39df", "4885f6"))  # RDI exact view group, RSI native null root.
        resource(t, index + 2)
        t.resume()
        stock_call(t, site)
        fragment.extend(t.finish())

    t = begin(*_GUARD)
    t.test_mask("native", 2)
    t.rel("0f85", "reject")  # No native dispatch/lowering yet.
    t.restore()
    t.replay()
    fragment.extend(t.finish())

    t = begin(*_RETIRE)
    t.test_mask("native", 2)
    t.rel("0f84", "stock")
    require(t, ("4d85ff",))  # Verify the original post-teardown null store.
    t.image()
    t.call("retire")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.at("stock")
    t.restore()
    t.replay(3, 7)
    fragment.extend(t.finish())

    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
