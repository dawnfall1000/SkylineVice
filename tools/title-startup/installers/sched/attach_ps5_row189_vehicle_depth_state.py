"""Byte audit of row 189's stock vehicle interior color-state publication.

The optional witness used to compare the live key against KEY before the
original interner. This installer now leaves the stock call and AX store alone;
KEY is only a build-time signature for the static recipe bytes.
"""

from installers.symbols import sym

EXPORTS = ()
_PE_SHIFT = 0x10000
CALL = sym("Row189VehicleDepthStateCall")
STORE = sym("Row189VehicleDepthStateStore")
INTERNER = sym("Row189VehicleDepthStateInterner")
STATE_GLOBAL = sym("Row189VehicleDepthStateStateGlobal")
WARMUP_READ = sym("Row189VehicleDepthStateWarmupRead")
RUNTIME_READ = sym("Row189VehicleDepthStateRuntimeRead")

_RT0 = bytes.fromhex("01 02 02 05 02 02 05 03")
_DEFAULT = bytes.fromhex("00 02 01 01 02 01 01 0f")
KEY = bytes.fromhex("00 01 00 00") + _RT0 + _DEFAULT * 7
_STOCK_CALL = "e8cd0570fd"
_CHECKS = (
    (sym("Row189RestVehicleChecksAnchor50"), bytes.fromhex(
        "c4e27d19056c930306c5fc100d5cd90206488d7dac8905ba55e806"
        "c70700010000c5fc114724c5fc114f04")),
    (sym("Row189VehicleDepthStateChecksAnchor8"), b"vehicleinteriordepthbounds\0"),
    (sym("Row189RestVehicleChecksTable56"), KEY[4:36]),
    (sym("ArenaAttachTable452"), _DEFAULT),
    (CALL, bytes.fromhex(_STOCK_CALL)),
    (STORE, bytes.fromhex("668905a255e806")),
    (WARMUP_READ, bytes.fromhex("440fb7254b55e806")),
    (RUNTIME_READ, bytes.fromhex("0fb70df9a6880766398828220100740e"
                                  "668988282201008088b223010020")),
    (INTERNER, bytes.fromhex("554889e54156534c8d35a255030d")),
)


def install_row189_vehicle_depth_state(scene_code, scene_code_rva,
                                       app_retarget, read_instructions):
    """Check only ELF-derived windows; all live keys go to the stock interner."""
    for elf, expected in _CHECKS:
        rva = elf + _PE_SHIFT
        if read_instructions(rva, len(expected)) != expected:
            raise ValueError(f"Unexpected row 189 vehicle depth-state bytes at PE {rva:#x}")
