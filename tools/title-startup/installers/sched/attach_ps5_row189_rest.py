"""Checked cuts for the two row-189 constant buffers and sky raw pair."""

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

_SYMBOLS = {
    name: f"skylinevice_row189_rest_{name}".encode()
    for name in ("buffer", "lifetime", "vehicle_state", "vehicle_warmup")
}
EXPORTS = tuple(_SYMBOLS.values())
SKY, AMBIENT, ROOT = sym("Row189RestGlobal1"), sym("Row189RestGlobal2"), sym("Row189RestGlobal3")
_PRODUCERS = (
    (sym("Row189RestProducersAnchor6"), "e8e0f62700", sym("InitializeRetailCountStrideBufferBacking"), True, sym("Row189RestProducersSite8")),
    (sym("Row189RestProducersAnchor9"), "e836cbfbfe", sym("InitializeRetailCountStrideBufferBacking"), True, sym("Row189RestProducersSite11")),
    (sym("Row189RestProducersAnchor12"), "e80fd83ffa", sym("CreateRetailTypedDisplayGridBuffer"), False, None),
    (sym("Row189RestProducersAnchor14"), "e84d5a18f9", sym("PrimRawviewRaw"), False, None),
)
# All simple RIP references to these cells, excluding producers and stock
# object ctor/reset writes. Interior shell aliases and indirects are separate.
_READERS = (
    (sym("Row189RestReadersAnchor16"), "488d0d0cfebe0c", SKY),
    (sym("Row189RestReadersAnchor17"), "488d0d2f03bf0c", SKY),
    (sym("Row189RestReadersAnchor18"), "488d1548a4390a", SKY),
    (sym("Row189RestReadersAnchor19"), "488d15eba4390a", SKY),
    (sym("Row189RestReadersAnchor20"), "488d1dbba4390a", SKY),
    (sym("Row189RestReadersAnchor21"), "488d0d47c2ec0b", SKY),
    (sym("Row189RestReadersAnchor22"), "488d0d26f5be0c", SKY),
    (sym("Row189RestReadersAnchor23"), "488d0df2430f07", SKY),
    (sym("Row189RestReadersAnchor24"), "488d0dc500ed0b", SKY),
    (sym("Row189RestReadersAnchor25"), "488d0d5d85ec0b", SKY),
    (sym("Row189RestReadersAnchor26"), "488d0d6927c90b", SKY),
    (sym("Row189RestReadersAnchor27"), "488d154c09f309", AMBIENT),
    (sym("Row189RestReadersAnchor28"), "4c8d350ffa330a", AMBIENT),
    (sym("Row189RestReadersAnchor29"), "488d05e908f309", AMBIENT),
    (sym("Row189RestReadersAnchor30"), "4c8d353913dc06", AMBIENT),
    (sym("Row189RestReadersAnchor31"), "488b35d8727a0a", ROOT),
    (sym("Row189RestReadersAnchor32"), "488b051344310d", ROOT),
    (sym("Row189RestReadersAnchor33"), "488b0587c02f0d", ROOT),
    (sym("Row189RestReadersAnchor34"), "488b15db7a7a0a", ROOT),
    (sym("Row189RestReadersAnchor35"), "488b057b717a0a", ROOT),
    (sym("Row189RestReadersAnchor36"), "488b05f6deec0b", ROOT),
    (sym("Row189RestReadersAnchor37"), "488b1518777a0a", ROOT),
    (sym("Row189RestReadersAnchor38"), "488b3532777a0a", ROOT),
)
_RETIRES = (
    (sym("Row189RestRetiresAnchor39"), "488d3d72473305", SKY),
    (sym("Row189RestRetiresAnchor40"), "488d3dac15dc06", AMBIENT),
    (sym("Row189RestRetiresAnchor41"), "488b1ded903305", ROOT),
    (sym("Row189RestRetiresAnchor42"), "48833d9843300500", ROOT),
)
# PMT material parameter wrapper 014C9D40. Its embedded structured view
# (`call 014CA270` at 014C9F40) is the integrated prim_misc cut; this module only
# byte-checks the object/aux layout around it and never patches that call.
# Vehicle interior depth-bounds: post-interner AX store and the warmup registration.
_VEHICLE_STATE = (sym("Row189VehicleDepthStateStore"), "668905a255e806")
_VEHICLE_WARMUP = (sym("Row189RestVehicleWarmupAnchor5"), "e8e9688cfe")
_VEHICLE_KEY = bytes.fromhex("00010000" "0102020502020503") + bytes.fromhex("00020101020101" "0f") * 7
_VEHICLE_CHECKS = (
    (sym("Row189RestVehicleChecksAnchor43"), "498b7e28488d95d0f7ffff4c89f6"),  # RDI=aux, RDX=&range, RSI=object
    (sym("PrimMiscAnchorsAnchor21"), "84c00f8464020000"),  # test al,al; je INT 41
    (sym("Row189RestVehicleChecksAnchor45"), "cd41e995fdffff"),  # stock failure path stays reachable
    (sym("Row189RestVehicleChecksAnchor46"), "488d0db414f108"),  # object class A3DB2F0
    (sym("Row189RestVehicleChecksAnchor47"), "488d0581efec08"),  # aux class A398DE0
    (sym("Row189RestVehicleChecksAnchor48"), "49890e"),
    (sym("Row189RestVehicleChecksAnchor49"), "49894640"),
    (sym("Row189RestVehicleChecksAnchor50"), "c4e27d19056c930306c5fc100d5cd90206488d7dac8905ba55e806"
                 "c70700010000c5fc114724c5fc114f04"),
    (sym("Row189VehicleDepthStateCall"), "e8cd0570fd"),
    (sym("Row189VehicleDepthStateWarmupRead"), "440fb7254b55e806"),  # reads the interned id
    (sym("Row189RestVehicleChecksAnchor53"), "49c70622000000" "6641c746081400"),  # attachments 0x22 ... 0x14
    (sym("Row189RestVehicleChecksAnchor54"), "31c0410fb6fc488d55c0488d4db0beffff0f0041b8ffffffff41b9ffffffff5050"),
    (sym("Row189VehicleDepthStateChecksAnchor8"), b"vehicleinteriordepthbounds\0".hex()),
    (sym("Row189RestVehicleChecksTable56"), _VEHICLE_KEY[4:36].hex()),
    (sym("ArenaAttachTable452"), _VEHICLE_KEY[12:20].hex()),
    (sym("Row189VehicleDepthStateInterner"), "554889e54156534c8d35a255030d"),
    (sym("Row189RestVehicleChecksAnchor59"), "554889e54157415641554154534881ecb8000000"),
    (sym("Row189RestVehicleChecksAnchor60"), "554889e5"),
)
_CHECKS = (
    *((site, stock) for site, stock, *_ in _PRODUCERS + _READERS + _RETIRES),
    _VEHICLE_STATE, _VEHICLE_WARMUP, *_VEHICLE_CHECKS,
    (sym("Row189RestChecksAnchor61"), "e83a8ad4fe"),
    (sym("Row189RestChecksAnchor62"), "e85e3a0000"),
    (sym("Row189RestChecksAnchor63"), "e8ab045804"),
    (sym("Row189RestChecksAnchor64"), "e94607fcff"),
    (sym("Row189RestChecksAnchor65"), "0f84c207fcff"),
    (sym("Row189RestChecksAnchor66"), "e8b9f7d800"),
    (sym("Row189RestChecksAnchor67"), "488905293b3405"),
    (sym("Row189RestChecksAnchor68"), "488905753c3405"),
    (sym("NestedDisplayBuffersNestedDisplayBuffersAnchor12"), "cd41"),
)


def install_row189_rest(scene_code, scene_code_rva, export_iat_rva, app_retarget, read_instructions):
    for site, original in _CHECKS:
        data = bytes.fromhex(original)
        if read_instructions(_pe(site), len(data)) != data:
            raise ValueError(f"Unexpected row 189 rest bytes at ELF {site:#010x}")
    iats = {name: export_iat_rva(symbol) for name, symbol in _SYMBOLS.items()}
    base, fragment, patches = scene_code_rva + len(scene_code), bytearray(), []

    def begin(site, stock, opcode):
        entry = base + len(fragment)
        patches.append((_pe(site), stock, entry, opcode))
        return _Thunk(entry, _pe(site), stock, iats)

    for site, stock, target, uniform, caller in _PRODUCERS:
        t = begin(site, stock, b"\xe8")
        if caller is not None:
            t.rel("488d05", _pe(caller))
            t.emit("48394508")
            t.rel("0f85", "stock")
        t.emit(b"\xbe" + struct.pack("<I", site))
        t.emit("488b9424000200004889e9")  # RDX=_SAVE spill, RCX=guest RBP
        t.image()
        t.call("buffer")
        t.emit("85c0")
        t.rel("0f84", "stock")
        t.emit("83f801")
        t.rel("0f84", "native")
        t.emit("83f803")
        t.rel("0f85", "reject")
        t.restore()
        t.emit("b000c3" if uniform else "cd410f0b")
        t.at("native")
        t.restore()
        t.emit("b001c3" if uniform else "b800000000c3")
        t.at("stock")
        t.restore()
        t.resume(target)  # Original caller RET and complete outgoing area intact.
        fragment.extend(t.finish())

    # Vehicle color state: retain the typed key after the stock interner returned AX.
    site, stock = _VEHICLE_STATE
    t = begin(site, stock, b"\xe9")
    t.emit("0fb7f04889ea")  # ESI = AX id, RDX = guest RBP
    t.image()
    t.call("vehicle_state")
    t.emit("83f802")
    t.rel("0f84", "reject")
    t.restore()
    t.replay(3, 7)  # mov [0AAE244C], ax
    fragment.extend(t.finish())

    # Vehicle warmup registration: native skip only without published stock effects.
    site, stock = _VEHICLE_WARMUP
    t = begin(site, stock, b"\xe8")
    t.emit(b"\xbe" + struct.pack("<I", site))
    t.emit("488b9424000200004889e9")  # RDX=_SAVE spill, RCX=guest RBP
    t.image()
    t.call("vehicle_warmup")
    t.emit("85c0")
    t.rel("0f84", "stock")
    t.emit("83f801")
    t.rel("0f85", "reject")
    t.restore()
    t.emit("c3")  # return to 03C5CFB7 with the two stock stack arguments untouched
    t.at("stock")
    t.restore()
    t.resume(sym("Row189RestVehicleChecksAnchor59"))
    fragment.extend(t.finish())

    for retire, sites in ((False, _READERS), (True, _RETIRES)):
        for site, stock, cell in sites:
            t = begin(site, stock, b"\xe9")
            t.emit(b"\xbe" + struct.pack("<I", cell) + b"\xba" + struct.pack("<I", retire))
            t.image()
            t.call("lifetime")
            t.emit("85c0")
            t.rel("0f85", "reject")
            t.restore()
            t.replay(3, len(bytes.fromhex(stock)))
            fragment.extend(t.finish())
    for patch in patches:
        app_retarget(*patch)
    scene_code.extend(fragment)
